import { Button } from "@yoophi/ui/components/button";
import type { Document, WorkUnit } from "../../entities/document";

export type WorkRange = WorkUnit & { end: number; files: number };

export function workRanges(doc: Document): WorkRange[] {
  if (!doc.blocks.length) return [];
  const units = doc.work_units ?? [];
  // Earlier releases appended blocks without recording where each submission began.
  const groups = units[0]?.start === 0 ? units : [{ start: 0, title: "작업 구분 전 변경" }, ...units];
  return groups.map((group, index) => {
    const end = groups[index + 1]?.start ?? doc.blocks.length;
    const files = new Set(doc.blocks.slice(group.start, end).flatMap(b => "file" in b ? [b.file] : []));
    return { start: group.start, end, files: files.size, title: group.title || `작업 ${index + 1}` };
  });
}

export function WorkList({ groups, current, onSelect }: {
  groups: WorkRange[]; current?: WorkRange; onSelect: (start: number) => void;
}) {
  return <nav className="work-nav" aria-label="작업 목록">
    {groups.length === 0 && <p>아직 게시된 변경이 없습니다.</p>}
    {groups.map(group => <Button type="button" key={group.start} variant="ghost"
      aria-current={group.start === current?.start} onClick={() => onSelect(group.start)}>
      <span>{group.title}</span><small>파일 {group.files}개 · 블록 {group.end - group.start}개</small>
    </Button>)}
  </nav>;
}
