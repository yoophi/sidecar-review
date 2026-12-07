# Mermaid 차트를 Archify 다이어그램으로 바꾸는 계획

작성일 2026-11-27. 구현 전 계획이고, 아래 세 가지 결정이 남아 있다.

## 결론

에이전트는 Archify JSON(수 KB)을 보내고, 앱이 설치된 Archify CLI로 HTML을 만들어 iframe에 띄운다. Mermaid는 대체 수단으로 남긴다.

## 조사에서 확인한 것

Archify 3.3.2(`~/project/ext/archify`, Apache-2.0)의 sequence 예제 하나로 쟀다.

| 항목 | 값 |
|---|---|
| 렌더 시간 | 0.16초 (`archify render sequence in.json out.html`) |
| 입력 JSON | 3,766바이트 |
| 출력 HTML | 940,961바이트 |
| 그중 공통 뷰어 템플릿 | 887,902바이트 |
| sandbox iframe 동작 | `sandbox="allow-scripts"`에서 오류 없음 (Chrome에서 확인) |
| 420px 높이 | 동작하지만 하단 조작부가 다이어그램을 가림 |

- Archify는 Mermaid를 그대로 그리지 않는다. 에이전트가 Mermaid의 뜻을 읽고 Archify JSON을 새로 써야 한다. 변환기는 없다.
- 렌더러가 `node:` 모듈을 쓴다. 웹뷰 안에서는 바로 돌지 않고 Node 18 이상이 필요하다.
- 결과물은 다이어그램 종류 10가지를 지원한다: architecture, workflow, sequence, dataflow, lifecycle, erd, class, tree, timeline, waterfall.

## 렌더 위치 비교

| 기준 | A. 에이전트가 HTML 전송 | B. 앱이 CLI 실행 (권장) | C. 렌더러를 웹뷰로 이식 |
|---|---|---|---|
| 앱 변경량 | 거의 없음 (`html` 블록 재사용) | Rust 어댑터 1개와 캐시 | 렌더러 10종 번들링 |
| 푸시 1건 크기 | 약 940KB, 2MB 한도에 2개 | 수 KB | 수 KB |
| 저장 크기 | `documents.json`에 HTML 누적 | JSON만 저장, HTML은 캐시 | JSON만 저장 |
| 실행 조건 | 에이전트 쪽 Node와 Archify | 사용자 PC의 Node와 Archify | 없음 |
| 잘못된 JSON 피드백 | 에이전트가 직접 확인 | 푸시 응답으로 즉시 반환 | 화면에서만 확인 |

B를 고른 이유: A는 지금도 되지만 다이어그램 12개짜리 리뷰가 11MB가 된다(940KB × 12). C는 Archify 버전이 오를 때마다 다시 이식해야 한다.

## 목표 흐름

```mermaid
sequenceDiagram
  participant A as 코딩 에이전트
  participant M as mcp_http
  participant S as ReviewService
  participant C as Archify CLI
  participant U as 리뷰 화면
  A->>M: push_review (블록의 diagram에 종류와 JSON)
  M->>S: push
  S->>C: render type in.json out.html
  alt 렌더 성공
    C-->>S: HTML
    S->>S: JSON 해시를 키로 캐시에 저장
    M-->>A: ok
  else 검증 실패
    C-->>S: 오류 문구
    M-->>A: isError와 오류 문구
  end
  U->>S: diagram_html(해시) 요청
  S-->>U: 캐시된 HTML
  U->>U: 보일 때 iframe에 넣음
```

## 단계

```mermaid
flowchart LR
  P0[0. 검증] --> P1[1. 계약] --> P2[2. 렌더] --> P3[3. 화면] --> P4[4. 지침]
```

| 단계 | 할 일 | 닿는 곳 |
|---|---|---|
| 0. 검증 | 다이어그램 10개를 한 문서에 띄워 메모리와 스크롤을 본다. Tauri 창(WKWebView)에서 sandbox iframe이 도는지 확인한다. | 코드 변경 없음 |
| 1. 계약 | `diff`·`code` 블록에 `diagram` 필드(종류와 Archify JSON)를 추가한다. `mermaid`는 그대로 둔다. | `domain.rs`, `mcp_http.rs`, `model.ts` |
| 2. 렌더 | `DiagramRenderer` 포트와 CLI 어댑터를 만든다. JSON 해시를 키로 앱 캐시 폴더에 HTML을 둔다. 렌더 실패는 `isError`로 돌려준다. | `application.rs`, `adapters/` 새 파일, `lib.rs` |
| 3. 화면 | `diagram`이 있으면 Archify iframe, 없으면 Mermaid를 그린다. iframe은 보일 때만 로드하고 높이를 600px로 늘린다. | `BlockView.tsx`, `HtmlFrame.tsx`, `styles.css` |
| 4. 지침 | 도구 설명과 스킬에 종류 대응표와 Archify 스킬 참조를 넣는다. | `mcp_http.rs`, `skills/sidecar-review/SKILL.md`, README |

## 종류 대응

| Mermaid | Archify | 지금 스킬이 권하는 용도 |
|---|---|---|
| `flowchart` | `workflow` 또는 `architecture` | 분기와 데이터 흐름 |
| `sequenceDiagram` | `sequence` | 주체 사이 호출 |
| `stateDiagram-v2` | `lifecycle` | 상태 변화 |
| `erDiagram` | `erd` | 지금은 안 씀 |
| `classDiagram` | `class` | 지금은 안 씀 |

## 위험

- **에이전트의 작성 비용이 오른다.** Mermaid는 몇 줄이면 되지만 Archify JSON은 스키마와 배치 규칙을 알아야 한다. "모든 코드 블록에 차트" 규칙을 그대로 두면 푸시가 느려지고 실패가 늘 수 있다.
- **Node 의존.** 지금 앱은 실행 파일 하나로 돈다. B안은 사용자 PC에 Node와 Archify가 있어야 한다.
- **화면 부하.** 다이어그램마다 약 1MB짜리 문서가 iframe에 뜬다. 보일 때만 로드하지 않으면 긴 리뷰에서 무거워진다.
- **버전 차이.** Archify JSON에는 `schema_version`이 있다. 설치본이 오래되면 에이전트가 쓴 JSON을 못 읽을 수 있다.

## 정해야 할 것

1. Mermaid를 완전히 없앨지, 간단한 차트용으로 남길지. 이 계획은 남기는 쪽이다.
2. Archify를 앱에 묶어 배포할지, 사용자가 설치한 스킬 경로(`~/.claude/skills/archify`)를 쓸지.
3. Node가 없는 PC에서 Mermaid로 대체할지, 안내 문구만 보일지.

## 시작 전에 확인할 것

- [ ] Tauri 창에서 Archify HTML이 sandbox iframe으로 뜨는지
- [ ] 다이어그램 10개를 한 문서에 띄웠을 때의 메모리 사용량
- [ ] `workflow`와 `lifecycle` 예제의 렌더 시간과 크기
- [ ] 에이전트가 스키마만 보고 유효한 JSON을 한 번에 쓰는 비율
- [ ] 위 세 가지 결정
