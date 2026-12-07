import { ChevronRight, Info } from "lucide-react";
import { Button } from "@yoophi/ui/components/button";
import { useEffect, useState } from "react";
import type { Document } from "../../entities/document";

const relative = new Intl.RelativeTimeFormat("ko");
// how long a pushed-to session stays marked NEW when nobody clicks it
const NEW_FOR_MS = 10 * 60_000;

/** "20분 전". Under a minute is "방금 전". */
function ago(ms: number, now: number) {
  const s = (now - ms) / 1000;
  for (const [unit, size] of [["day", 86400], ["hour", 3600], ["minute", 60]] as const)
    if (s >= size) return relative.format(-Math.floor(s / size), unit);
  return "방금 전";
}

export function SessionList(props: { docs: Document[]; current: Document; onSelect: (session: string) => void }) {
  // re-render so "n분 전" keeps moving while no document changes
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 30_000);
    return () => clearInterval(timer);
  }, []);
  // when each session was last clicked; in memory only, so a restart re-marks whatever is still recent
  const [seen, setSeen] = useState<Record<string, number>>({});
  const isNew = (d: Document) =>
    d.updated_at > (seen[d.session] ?? 0) && Math.max(now, Date.now()) - d.updated_at < NEW_FOR_MS;
  // one group per agent conversation, latest activity first; reviews that named no conversation go last
  const groups = new Map<string, Document[]>();
  for (const d of [...props.docs].reverse()) {
    const id = d.origin.agent_session_id;
    groups.set(id, [...(groups.get(id) ?? []), d]);
  }
  const unnamed = groups.get("");
  if (groups.delete("")) groups.set("", unnamed!);
  return (
    <nav className="session-nav" aria-label="세션">
      {[...groups].map(([id, docs]) => (
        <details className="session-group" key={id} open>
          <summary title={id || undefined}>
            <ChevronRight size={13} className="disclosure" aria-hidden />
            <strong>{docs[0].origin.agent || (id ? "에이전트" : "세션 정보 없음")}</strong>
            {id && <code>{id}</code>}
          </summary>
          {docs.map((d) => (
            <div className="session-entry" data-current={d === props.current || undefined} key={d.session}>
              <Button className="session-choice" variant="ghost" type="button" aria-current={d === props.current}
                onClick={() => {
                  setSeen((previous) => ({ ...previous, [d.session]: Date.now() }));
                  props.onSelect(d.session);
                }}>
                <strong title={d.session}>{d.session}</strong>
                <span className="session-goal">{d.goal}</span>
                <span className="session-updated">
                  {isNew(d) && <mark>NEW</mark>}
                  {d.updated_at ? ago(d.updated_at, Math.max(now, Date.now())) : "업데이트 시각 없음"}
                </span>
              </Button>
              <details className="origin-details">
                <summary title="세션 정보" aria-label={`${d.session} 세션 정보`}><Info size={14} aria-hidden /></summary>
                <dl>
                  <dt>에이전트</dt><dd>{d.origin.agent || "기록 없음"}</dd>
                  <dt>작업 디렉터리</dt><dd>{d.origin.cwd || "기록 없음"}</dd>
                  <dt>세션 ID</dt><dd>{d.origin.agent_session_id || "기록 없음"}</dd>
                  <dt>생성 시각</dt><dd>{d.created_at ? new Date(d.created_at).toLocaleString("sv-SE") : "기록 없음"}</dd>
                </dl>
              </details>
            </div>
          ))}
        </details>
      ))}
    </nav>
  );
}
