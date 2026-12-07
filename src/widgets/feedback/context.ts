import type { Document } from "../../entities/document/model";

export const sidecarEndpoint = "http://127.0.0.1:7437/mcp";

export function feedbackContext(doc: Pick<Document, "session" | "goal" | "origin">, file: string | undefined, text: string) {
  const { agent, agent_session_id, cwd } = doc.origin;
  const binding = JSON.stringify({ session: doc.session, agent, agent_session_id });
  return [
    `Sidecar Review session: ${doc.session}`,
    `리뷰 목표: ${doc.goal || "미지정"}`,
    `작업 디렉터리: ${cwd || "미할당"}`,
    `코딩 에이전트: ${agent || "미할당"}`,
    `코딩 에이전트 세션 ID: ${agent_session_id || "미할당"}`,
    `선택한 파일: ${file || "전체 리뷰"}`,
    `Sidecar Review MCP: ${sidecarEndpoint}`,
    "",
    `get_review 대상: ${binding}`,
    `반영할 때 같은 session으로 push_review를 호출하고 expected_origin에 ${JSON.stringify(doc.origin)} 값을 지정하세요.`,
    "세션이 미할당이거나 현재 대화와 다르면 사용자가 대상을 확인한 뒤 진행하세요.",
    "",
    "피드백 원문",
    text,
  ].join("\n");
}
