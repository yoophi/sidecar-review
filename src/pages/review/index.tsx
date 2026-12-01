import { useState, type ReactNode } from "react";
import { ArrowDownUp, Check, Columns2, Copy, Files, Layers2, PanelLeft, Rows2, SquareTerminal } from "lucide-react";
import { Button } from "@yoophi/ui/components/button";
import { CollapsibleResizablePanels } from "@yoophi/ui/components/collapsible-resizable-panels";
import { useDocuments } from "../../entities/document";
import { DocumentView } from "../../widgets/document-view";
import { FileList } from "../../widgets/file-list";
import { SessionList } from "../../widgets/session-list";

const endpoint = "http://127.0.0.1:7437/mcp";
const connectCommand = `claude mcp add --transport http sidecar ${endpoint}`;

function WaitingForReview() {
  const [result, setResult] = useState("");
  async function copyCommand() {
    try {
      await navigator.clipboard.writeText(connectCommand);
      setResult("연결 명령을 복사했습니다.");
    } catch {
      setResult("명령을 선택한 뒤 복사해 주세요.");
    }
  }
  return (
    <main className="review-empty">
      <div className="connection-card">
        <span className="empty-symbol"><Layers2 size={26} aria-hidden /></span>
        <h1>첫 리뷰를 기다리고 있습니다</h1>
        <p>코딩 에이전트가 리뷰를 보내면 세션별로 코드와 변경 내용을 확인할 수 있습니다.</p>
        <div className="connection-label"><SquareTerminal size={15} aria-hidden /> Claude Code 연결 명령</div>
        <div className="connection-command">
          <code>{connectCommand}</code>
          <Button size="icon" variant="ghost" type="button" aria-label="연결 명령 복사" title="연결 명령 복사" onClick={copyCommand}>
            {result === "연결 명령을 복사했습니다." ? <Check /> : <Copy />}
          </Button>
        </div>
        {result && <span className="copy-result" role="status">{result}</span>}
      </div>
    </main>
  );
}

export function ReviewPage() {
  const docs = useDocuments();
  const [selected, setSelected] = useState<string>();
  const [picked, setPicked] = useState<{ session: string; file?: string }>();
  const [split, setSplit] = useState(false);
  const current = docs.find((d) => d.session === selected) ?? docs[docs.length - 1];
  const file = picked?.session === current?.session ? picked?.file : undefined;
  const showDiffControls = current?.blocks.some((b) => b.type === "diff" && (!file || b.file === file));

  return (
    <div className="review-app">
      <header className="review-chrome">
        <div className="app-identity">
          <span className="app-mark"><PanelLeft size={19} strokeWidth={2} aria-hidden /></span>
          <strong>Sidecar Review</strong>
          {current && <span className="session-crumb" title={current.session}>{current.session}</span>}
        </div>
        {showDiffControls ? (
          <div className="diff-tools" role="group" aria-label="Diff 보기 방식">
            <span className="tool-label">Diff 보기</span>
            <div className="mode-switch">
              <Button type="button" variant="ghost" aria-pressed={!split} onClick={() => setSplit(false)}><Rows2 /> 인라인</Button>
              <Button type="button" variant="ghost" aria-pressed={split} onClick={() => setSplit(true)}><Columns2 /> 나란히</Button>
            </div>
          </div>
        ) : <span className="endpoint" title={endpoint}><ArrowDownUp size={14} aria-hidden /> MCP · 127.0.0.1:7437</span>}
      </header>
      {current ? (
        <div className="review-workspace">
          <SplitPane id="sessions" title={<span className="panel-heading"><Layers2 />세션 <small>{docs.length}</small></span>}
            initialWidth={22} navigation={<SessionList docs={docs} current={current} onSelect={setSelected} />}>
            <SplitPane id="files" title={<span className="panel-heading"><Files />파일</span>}
              initialWidth={24} navigation={<FileList doc={current} current={file} onSelect={(file) => setPicked({ session: current.session, file })} />}>
              <DocumentView doc={current} file={file} split={split} />
            </SplitPane>
          </SplitPane>
        </div>
      ) : <WaitingForReview />}
    </div>
  );
}

function SplitPane({ id, title, initialWidth, navigation, children }: {
  id: string;
  title: ReactNode;
  initialWidth: number;
  navigation: ReactNode;
  children: ReactNode;
}) {
  const key = `sidecar-review.pane.${id}`;
  const [width] = useState(() => {
    const stored = Number(localStorage.getItem(key));
    return stored >= 10 && stored <= 40 ? stored : initialWidth;
  });

  return (
    <CollapsibleResizablePanels
      className="review-split"
      leftPanel={{
        id, title, content: navigation, contentClassName: "review-pane",
        keepMounted: true, defaultSize: `${width}%`, minSize: "10%", maxSize: "40%",
      }}
      rightPanel={{
        id: `${id}-content`, title: null, showTitle: false, content: children,
        contentClassName: "review-pane review-content", defaultSize: `${100 - width}%`,
      }}
      onStateChange={({ collapsedPanel, leftSize }) => {
        if (!collapsedPanel) localStorage.setItem(key, String(leftSize));
      }}
    />
  );
}
