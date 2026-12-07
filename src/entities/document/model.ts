import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Block =
  | { type: "diff"; title: string; file: string; before: string; after: string; mermaid: string }
  | { type: "code"; title: string; file: string; code: string; mermaid: string }
  | { type: "mermaid"; title: string; source: string }
  | { type: "html"; title: string; html: string };

export type Origin = { agent: string; cwd: string; agent_session_id: string };
export type WorkUnit = { start: number; title: string };
export type Delivery = "agent" | "cli";
export type FeedbackPhase = "queued" | "running" | "applied" | "failed" | "uncertain" | "cancelled";
export type Feedback = {
  id: string; text: string; file?: string | null; origin: Origin; delivery: Delivery;
  phase: FeedbackPhase; created_at: number; reply: string;
};

/** One coding-agent session. The most recently updated document comes last.
 * `created_at` and `updated_at` are Unix ms; 0 in documents saved before the app recorded them.
 * `origin` is what the agent said about itself; a field it left out is "". */
export type Document = {
  session: string;
  goal: string;
  blocks: Block[];
  work_units: WorkUnit[];
  created_at: number;
  updated_at: number;
  origin: Origin;
  feedback: Feedback[];
};

export function useDocuments() {
  const [docs, setDocs] = useState<Document[]>([]);
  useEffect(() => {
    let active = true;
    let received = false;
    const unlisten = listen<Document[]>("documents", (event) => {
      received = true;
      if (active) setDocs(event.payload);
    });
    unlisten.then(async () => {
      const initial = await invoke<Document[]>("documents");
      if (active && !received) setDocs(initial);
    });
    return () => { active = false; unlisten.then((off) => off()); };
  }, []);
  return docs;
}
