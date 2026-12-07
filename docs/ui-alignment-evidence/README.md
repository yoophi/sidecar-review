# 네 앱 UI 비교

네 앱 모두 Tailwind CSS와 shadcn/ui 기반 `@yoophi/ui`를 사용한다. 공유 패키지는
`agentic-workspace`의 `c3aafbed7a173fd14113c1cb19f645ae97024a66`에
고정되어 있으며 각 앱의 워크스페이스 안에서 해석된다.
[공통 UI 계약](ui-contract.md)에 테마, 명령줄, 패널과 키보드 기준을 기록했다.

| 앱 | 기본 창 전 → 후 (1320×840) | 좁은 창 전 → 후 (900×640) |
| --- | --- | --- |
| sidecar-review | [전](sidecar/before-wide.png) · [후](sidecar/after-wide.png) | [전](sidecar/before-narrow.png) · [후](sidecar/after-narrow.png) |
| mindmap-app | [전](mindmap/before-1320x840.png) · [후](mindmap/after-1320x840.png) | [전](mindmap/before-900x640.png) · [후](mindmap/after-900x640.png) |
| box.md | [전](box/before-desktop.png) · [후](box/after-desktop.png) | [전](box/before-narrow.png) · [후](box/after-narrow.png) |
| Prompt DAG | [전](dag/before-standard.png) · [후](dag/after-standard.png) | [전](dag/before-narrow.png) · [후](dag/after-narrow.png) |

| 공통 요소 | 대비 |
| --- | ---: |
| 기본 텍스트 / 배경 | 10.80:1 |
| 보조 텍스트 / 사이드바 | 5.65:1 |
| 주요 버튼 레이블 / 배경 | 8.54:1 |
| 포커스 링 / 사이드바 | 4.96:1 |
| 입력 경계·분할 핸들 / 사이드바 | 3.22:1 |

비교 화면에서는 각 앱 고유의 작업 표면을 유지했다. Sidecar Review는 CodeMirror
diff의 추가·삭제 표시를, Mindmap은 DOM/SVG 캔버스의 가지 색과 아웃라인을,
box.md는 문서 편집 도구와 접을 수 있는 대화 패널을 유지한다. Prompt DAG는 조건
분기와 실행 상태 색을 유지하고 인스펙터와 실행 프롬프트를 한 패널의 탭으로 제공한다.

## 앱별 회귀 검증

- [sidecar-review](sidecar/README.md)에서 파일 선택, diff 보기 전환, 키보드
  리사이즈와 너비 복원을 확인했다. 현재 앱에 댓글 작성 기능은 없다.
- [mindmap-app](mindmap/README.md)에서 노드 편집, 이동·재정렬과 줌을 확인했다.
  macOS 앱에서 파일을 저장하고 다시 열었다.
- [box.md](box/README.md)에서 문서 전환·저장, 키보드 동작, 패널 접기·복원 및
  Playwright 회귀 15개를 확인했다.
- [Prompt DAG](dag/README.md)에서 조건·실행 상태, 프롬프트 합성과 네이티브
  MCP 반영을 확인했다. 저장·열기는 Rust 왕복 테스트를 통과했다.
  macOS 파일 대화상자의 직접 자동화 검증은 미완료다.

## 독립 빌드

네 저장소의 새 임시 체크아웃에 변경 파일을 적용한 뒤 HTTPS로 서브모듈을
초기화했다. 네 앱 모두 같은 커밋을 가져왔으며, `pnpm install --frozen-lockfile`,
타입 검사와 Vite 빌드가 통과했다. 각 CSS 산출물에서 공유 버튼 유틸리티와
Geist를 확인했으며 Tailwind 초기화 중복이나 처리되지 않은 `@source`가 없었다.
`box.md`의 편집기와 UI 패키지 스캔 경로는 Tailwind가 처리하는 테마 엔트리로
옮겼다.

box.md Rust 워크스페이스는 1,018개 테스트 통과와 기존 무시 9개를 기록했다.
