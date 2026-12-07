import { useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@yoophi/ui/components/button";
import { Copy, MessageSquare, Send } from "lucide-react";
import type { Delivery, Document, Origin } from "../../entities/document";
import { FeedbackItem, submitFeedback } from "./feedback-item";
import { feedbackContext } from "./context";

function AgentSettings({ session, origin, locked }: { session: string; origin: Origin; locked: boolean }) {
  const [draft, setDraft] = useState(origin);
  const [message, setMessage] = useState("");
  return <details className="feedback-settings">
    <summary>에이전트 연결 · {origin.agent || "미할당"}</summary>
    <form onSubmit={async (event) => {
      event.preventDefault();
      try {
        await invoke("bind_agent", { session, expected: origin, origin: draft });
        setMessage("저장했습니다.");
      } catch (error) { setMessage(String(error)); }
    }}>
      <label>코딩 에이전트<input list="review-agents" value={draft.agent} disabled={locked}
        onChange={(e) => setDraft({ ...draft, agent: e.target.value, agent_session_id: "" })} /></label>
      <datalist id="review-agents">{["claude", "codex", "pi"].map(a => <option key={a} value={a} />)}</datalist>
      <label>작업 디렉터리<input value={draft.cwd} disabled={locked} onChange={(e) => setDraft({ ...draft, cwd: e.target.value, agent_session_id: "" })} /></label>
      <label>에이전트 세션 ID<input value={draft.agent_session_id} disabled={locked} onChange={(e) => setDraft({ ...draft, agent_session_id: e.target.value })} /></label>
      <Button type="submit" size="sm" variant="outline" disabled={locked}>연결 저장</Button>
      {message && <span role="status">{message}</span>}
    </form>
  </details>;
}

export function ReviewFeedback({ doc, file }: { doc: Document; file?: string }) {
  const [text, setText] = useState("");
  const [delivery, setDelivery] = useState<Delivery>("agent");
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState(false);
  const sending = useRef(false);
  const receipt = useRef<{ key: string; id: string } | undefined>(undefined);
  const active = doc.feedback.find(f => f.phase === "queued" || f.phase === "running");
  const bound = Boolean(doc.origin.agent.trim() && doc.origin.agent_session_id.trim());

  async function send() {
    if (sending.current || !text.trim() || active || !bound) return;
    sending.current = true;
    setBusy(true);
    const key = JSON.stringify([doc.origin, file, delivery, text]);
    if (receipt.current?.key !== key) receipt.current = { key, id: crypto.randomUUID() };
    try {
      await submitFeedback(doc.session, doc.origin, receipt.current.id, text, file, delivery);
      receipt.current = undefined;
      setText(""); setNotice("피드백을 등록했습니다.");
    } catch (error) { setNotice(String(error)); }
    finally { sending.current = false; setBusy(false); }
  }

  async function copy() {
    try { await navigator.clipboard.writeText(feedbackContext(doc, file, text)); setNotice("피드백과 컨텍스트를 복사했습니다."); }
    catch { setNotice("클립보드에 복사하지 못했습니다. 입력 내용을 유지했습니다."); }
  }

  return <section className="review-feedback" aria-label="리뷰 피드백">
    <div className="feedback-title"><h2><MessageSquare size={15} /> 피드백</h2>
      <AgentSettings key={JSON.stringify(doc.origin)} session={doc.session} origin={doc.origin} locked={!!active} />
    </div>
    {doc.feedback.length > 0 && <details className="feedback-history" key={doc.session} open>
      <summary>피드백 기록 ({doc.feedback.length})</summary>
      <ol>{doc.feedback.map(f => <FeedbackItem key={f.id} feedback={f} session={doc.session} active={!!active} />)}</ol>
    </details>}
    <textarea aria-label="피드백 원문" placeholder="이 리뷰에 대한 피드백을 입력하세요" rows={2}
      disabled={busy} value={text} onChange={e => {setText(e.target.value);setNotice("");}} />
    <div className="feedback-actions">
      <select aria-label="피드백 수신 방식" value={delivery} onChange={e => setDelivery(e.target.value as Delivery)}>
        <option value="agent">연결된 에이전트가 폴링</option>
        <option value="cli">CLI 세션 재개</option>
      </select>
      <Button type="button" size="sm" disabled={!text.trim() || !bound || !!active || busy} onClick={send}><Send /> 보내기</Button>
      <Button type="button" size="sm" variant="outline" disabled={!text.trim()} onClick={copy}><Copy /> 컨텍스트와 함께 복사</Button>
    </div>
    <div className="feedback-notice" role="status">{notice || (!bound ? "보내려면 에이전트와 세션 ID를 연결하세요." : "")}</div>
  </section>;
}
