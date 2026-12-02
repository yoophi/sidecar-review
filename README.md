# Sidecar Review

코딩 에이전트가 세션 중에 바꾼 핵심 코드를 MCP로 보내면 데스크탑 앱에 바로 뜬다. 세션 하나가 문서 하나다.

```mermaid
flowchart LR
  A[코딩 에이전트] -- "POST /mcp · push_review" --> M[mcp_http]
  subgraph Tauri 프로세스
    M --> S[ReviewService]
    S --> R[(FileRepo)]
    S --> N[TauriNotifier]
  end
  N -- "emit documents" --> U[React 화면]
```

MCP 서버는 앱 프로세스 안에서 `127.0.0.1:7437`로 돈다. 앱이 켜져 있어야 에이전트가 붙는다.

## 실행

```sh
pnpm install
pnpm tauri dev --runner cargo-gc
```

Cargo 는 `cargo gc` 로 실행한다(`cargo gc build`, `cargo gc test`, `cargo gc clippy` 등). 빌드 후 더 이상 쓸 수 없는 `target/` 산출물을 정리해 준다. 설치: `brew tap leostera/cargo-gc https://github.com/leostera/cargo-gc && brew install leostera/cargo-gc/cargo-gc` 또는 `cargo install cargo-gc --locked`.

## 에이전트 연결

```sh
claude mcp add --transport http sidecar http://127.0.0.1:7437/mcp
```

도구는 `push_review` 하나다. `session`이 같으면 `blocks`가 그 문서 뒤에 이어 붙는다.

| type | 필드 | 화면 |
|---|---|---|
| `diff` | `file`, `before`, `after` | CodeMirror unified diff, 안 바뀐 줄은 접힘 |
| `code` | `file`, `code` | CodeMirror 읽기 전용 |
| `mermaid` | `source` | Mermaid 다이어그램 |
| `html` | `html` | sandbox iframe (차트·다이어그램) |

모든 블록에 한 줄짜리 `title`을 붙일 수 있다.

```json
{
  "session": "feat/login-retry",
  "goal": "로그인 실패 시 재시도 횟수 제한",
  "blocks": [
    { "type": "diff", "title": "실패 횟수 확인 추가", "file": "src/auth.ts", "before": "return verify(user, pw);", "after": "if (user.tries > 5) throw new Locked();\nreturn verify(user, pw);" }
  ]
}
```

## 구조

Rust (`src-tauri/src`, hexagonal)

- `domain.rs` — `Document`, `Block`
- `application.rs` — `ReviewService`와 포트(`DocumentRepository`, `DocumentNotifier`)
- `adapters/` — `mcp_http`(inbound), `tauri_ui`(inbound command + outbound emit), `file_repo`(outbound, 앱 데이터 폴더의 `documents.json`)
- `lib.rs` — 조립

React (`src`, Feature-Sliced Design)

- `app` → `pages/review` → `widgets/{session-list,document-view}` → `entities/document` → `shared/ui`

## 테스트

```sh
cd src-tauri && cargo gc test
```
