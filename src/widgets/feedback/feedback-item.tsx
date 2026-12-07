import { useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@yoophi/ui/components/button";
import type { Delivery, Feedback, FeedbackPhase, Origin } from "../../entities/document";

const labels: Record<FeedbackPhase, string> = {
  queued: "수신 대기", running: "처리 중", applied: "반영 완료",
  failed: "실패", uncertain: "반영 여부 확인 필요", cancelled: "취소됨",
};

export function submitFeedback(session: string, origin: Origin, id: string, text: string,
  file: string | null | undefined, delivery: Delivery) {
  const { agent, agent_session_id, cwd } = origin;
  return invoke<void>("submit_feedback", { address: { session, agent, agent_session_id },
    cwd, id, text, file: file ?? null, delivery });
}

export function FeedbackItem({ feedback: f, session, active }: { feedback: Feedback; session: string; active: boolean }) {
  const [edit, setEdit] = useState<{ original: string; text: string; id: string }>();
  const [notice, setNotice] = useState("");
  const [saving, setSaving] = useState(false);
  const sending = useRef(false);
  const queued = f.phase === "queued";

  async function save() {
    if (!edit || sending.current) return;
    sending.current = true;
    setSaving(true);
    try {
      if (queued) {
        await invoke("edit_feedback", { session, id: f.id, expected: edit.original, text: edit.text });
      } else {
        await submitFeedback(session, f.origin, edit.id, edit.text, f.file, f.delivery);
      }
      setEdit(undefined);
      setNotice(queued ? "수정했습니다." : "수정본을 새 피드백으로 보냈습니다.");
    } catch (error) { setNotice(String(error)); }
    finally { sending.current = false; setSaving(false); }
  }

  return <li>
    <strong>{labels[f.phase]}</strong>{f.file && <small>{f.file}</small>}
    <p>{f.text}</p>{f.reply && <p className="agent-reply">{f.reply}</p>}
    {edit ? <form onSubmit={event => { event.preventDefault(); void save(); }}>
      <textarea aria-label="피드백 수정 원문" autoFocus disabled={saving} rows={3} value={edit.text}
        onChange={event => setEdit({ ...edit, text: event.target.value })} />
      <div className="feedback-actions">
        <Button size="sm" type="submit" disabled={saving || !edit.text.trim() || edit.text === f.text || (!queued && active)}>
          {queued ? "수정 저장" : "수정본 새로 보내기"}
        </Button>
        <Button size="sm" type="button" variant="outline" disabled={saving}
          onClick={() => { setEdit(undefined); setNotice(""); }}>편집 취소</Button>
      </div>
    </form> : <div className="feedback-actions">
      <Button size="sm" type="button" variant="outline" onClick={() => {
        setEdit({ original: f.text, text: f.text, id: crypto.randomUUID() }); setNotice("");
      }}>수정</Button>
      {(queued || (f.phase === "running" && f.delivery === "agent")) &&
        <Button size="sm" type="button" variant="outline" onClick={async () => {
          try { await invoke("cancel_feedback", { session, id: f.id }); }
          catch (error) { setNotice(String(error)); }
        }}>{queued ? "대기 취소" : "수신 종료 · 반영 여부 직접 확인"}</Button>}
    </div>}
    {notice && <span role="status">{notice}</span>}
  </li>;
}
