import { Braces, Code2, FileDiff, Folder, GitBranch, LayoutTemplate } from "lucide-react";
import { BlockView, type Document, type WorkUnit } from "../../entities/document";

const kinds = {
  diff: { label: "변경 사항", Icon: FileDiff },
  code: { label: "코드", Icon: Code2 },
  mermaid: { label: "다이어그램", Icon: GitBranch },
  html: { label: "HTML", Icon: LayoutTemplate },
};

export function DocumentView({ doc, file, work, split }: {
  doc: Document; file?: string; work?: WorkUnit & { end: number }; split: boolean;
}) {
  const start = work?.start ?? 0;
  const blocks = work ? doc.blocks.slice(start, work.end) : doc.blocks;
  const visible = blocks.map((block, i) => ({ block, number: start + i + 1 }))
    .filter(({ block }) => !file || ("file" in block && block.file === file));
  return (
    <main className="review-document" aria-label="리뷰 본문">
      <div className="document-sheet">
        <header className="document-title">
          <div className="document-context">
            {doc.origin.cwd && <span title={doc.origin.cwd}><Folder size={14} aria-hidden />{doc.origin.cwd.split(/[\\/]/).filter(Boolean).pop() || doc.origin.cwd}</span>}
            {doc.origin.agent && <span>{doc.origin.agent}</span>}
            <span>블록 {visible.length}개</span>
          </div>
          <h1>{work?.title || doc.goal || doc.session}</h1>
          {file && <p className="document-filter"><Braces size={14} aria-hidden /><code>{file}</code></p>}
        </header>
        {visible.length === 0 && <p className="no-blocks">아직 표시할 리뷰 블록이 없습니다.</p>}
        {visible.map(({ block, number }) => {
          const { label, Icon } = kinds[block.type];
          return (
            <section className="review-block" key={number}>
              <header className="block-head">
                <div className="block-meta"><span><Icon size={14} aria-hidden />{label}</span>
                  {"file" in block && !file && <code title={block.file}>{block.file}</code>}
                </div>
                <h2><span className="block-number">{number}.</span> {block.title || label}</h2>
              </header>
              <div className="block-body"><BlockView block={block} split={split} /></div>
            </section>
          );
        })}
      </div>
    </main>
  );
}
