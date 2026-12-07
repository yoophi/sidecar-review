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
git submodule update --init
pnpm install
pnpm tauri dev --runner cargo-gc
```

Cargo 는 `cargo gc` 로 실행한다(`cargo gc build`, `cargo gc test`, `cargo gc clippy` 등). 빌드 후 더 이상 쓸 수 없는 `target/` 산출물을 정리해 준다. 설치: `brew tap leostera/cargo-gc https://github.com/leostera/cargo-gc && brew install leostera/cargo-gc/cargo-gc` 또는 `cargo install cargo-gc --locked`.

## 에이전트 연결

```sh
claude mcp add --transport http sidecar http://127.0.0.1:7437/mcp
```

에이전트가 리뷰를 만들 때는 `push_review`를 호출한다. `agent`, `cwd`, `agent_session_id`를 함께 보내면 세션 목록의 ⓘ 아이콘에 나온다. `session`이 같으면 `blocks`가 그 문서 뒤에 이어 붙는다.

| type | 필드 | 화면 |
|---|---|---|
| `diff` | `file`, `before`, `after`, `mermaid` | CodeMirror unified diff, 안 바뀐 줄은 접힘 |
| `code` | `file`, `code`, `mermaid` | CodeMirror 읽기 전용 |
| `mermaid` | `source` | Mermaid 다이어그램 |
| `html` | `html` | sandbox iframe (차트·다이어그램) |

모든 블록에 한 줄짜리 `title`을 붙일 수 있다. `diff`·`code` 블록의 `mermaid`는 그 코드를 설명하는 다이어그램이고 코드 위에 그려진다. 다이어그램 없이도 명백한 코드에서만 뺀다.

화면은 세션 목록 | 선택한 세션의 목표와 파일 목록 | 내용, 세 칸이다. 파일 목록에서 파일을 고르면 그 파일의 `diff`·`code` 블록만 남는다. diff는 기본이 inline이고 "diff 나란히 보기"를 켜면 side by side로 바뀐다.

```json
{
  "session": "feat/login-retry",
  "goal": "로그인 실패 시 재시도 횟수 제한",
  "blocks": [
    { "type": "diff", "title": "실패 횟수 확인 추가", "file": "src/auth.ts", "before": "return verify(user, pw);", "after": "if (user.tries > 5) throw new Locked();\nreturn verify(user, pw);" }
  ]
}
```

### 파일별·작업별 보기

**파일별**은 선택한 파일이 등장하는 모든 코드·diff 블록을 보여 준다. **작업별**은 같은 변경을 위해 함께 게시한 여러 파일과 다이어그램을 묶어 보여 준다. 하나의 논리적 변경마다 `push_review`를 한 번 호출하고 `work_title`에 작업 이름을 넣는다. 리뷰 전체의 `goal`은 그대로 유지한다. 피드백 완료로 게시한 블록도 한 작업으로 기록된다. 작업 경계가 저장되지 않은 이전 블록은 **작업 구분 전 변경**에서 볼 수 있다.

## 리뷰에서 피드백 보내기

리뷰의 **에이전트 연결**에서 에이전트, 작업 폴더와 실제 대화의 세션 ID를 확인한다. 예전 리뷰에서 빠진 값은 여기서 저장할 수 있다. `session`은 Sidecar 리뷰 이름이고 `agent_session_id`는 CLI가 발급한 대화 ID다.

- 에이전트가 작업 중이면 **연결된 에이전트가 폴링**을 선택하고 보낸다. 에이전트가 아래 MCP 절차로 수신할 때까지 요청은 디스크에 남는다.
- 기존 CLI 대화를 이어가려면 **CLI 세션 재개**를 선택한다. 앱의 로컬 워커가 Claude, Codex 또는 pi를 지정한 작업 폴더에서 실행한다. 해당 CLI가 설치·로그인되어 있고 전체 세션 UUID가 있어야 한다. 이미 작업 중인 대화에는 첫 번째 방식을 쓴다.
- **컨텍스트와 함께 복사**는 리뷰 이름·목표, 작업 폴더, 에이전트·대화 ID, 선택한 파일, MCP 주소, 여러 줄 원문을 클립보드에 쓴다. 입력은 그대로 남고 붙여넣기 전까지 요청 등록이나 CLI 호출은 없다. 수동 반영은 `get_review`로 확인한 뒤 `expected_origin`을 지정한 `push_review`로 같은 리뷰에 게시한다.

에이전트 MCP 수신은 모든 호출에 같은 `session`, `agent`, `agent_session_id`를 보낸다.

1. `poll_feedback`의 첫 조회에서 받은 `version`을 다음 호출의 `after`에 넣는다. `wait_ms: 30000`으로 새 요청을 기다린다. 스킬의 `scripts/wait_feedback.py`가 모델 호출 없이 대기·재접속하고 요청 ID를 한 번 출력한다.
2. `request_id`가 있으면 새 UUID를 `claim_id`로 보내 `claim_feedback`을 한 번 성공시킨다. 응답의 `text`, `file`, `origin`을 해당 대화에서 처리한다.
3. 같은 두 ID로 `finish_feedback`에 `status`, `reply`, 변경된 `blocks`를 보낸다. 응답 유실 시 같은 완료 요청을 다시 보낼 수 있다. 완료 기록과 블록은 함께 저장된다.

수신 뒤 실행 결과가 불분명하면 기록에 **반영 여부 확인 필요**가 표시된다. 작업 폴더와 대화를 확인한 후 새 요청을 보낸다. 피드백 기록의 **수정**에서 수신 대기 중인 원문을 고칠 수 있다. 이미 수신했거나 종료한 요청은 **수정본 새로 보내기**로 같은 대상에 후속 요청을 등록한다. 기존 원문과 답변도 기록에 남는다.

## 에이전트 스킬

앱에는 `skills/sidecar-review/SKILL.md`와 로컬 피드백 수신기가 함께 들어 있다. 실행 중인 앱의 MCP `initialize` 응답에서 스킬 경로를 확인할 수 있다. macOS 기본 설치 직후에는 다음 명령으로 소스 체크아웃 없이 연결을 확인한다.

```sh
python3 "/Applications/Sidecar Review.app/Contents/Resources/skills/sidecar-review/scripts/wait_feedback.py" --check
```

스킬은 기존 리뷰의 세션 연결을 확인하거나 첫 리뷰를 게시한 직후 피드백 감시를 시작하고, 요청을 처리한 뒤 다시 대기한다. 이 저장소의 Claude Code는 `.claude/skills/sidecar-review` 링크로 같은 스킬을 읽는다. 다른 프로젝트의 Claude Code에서 자동으로 찾게 하려면 설치본의 스킬을 연결한다.

```sh
ln -s "/Applications/Sidecar Review.app/Contents/Resources/skills/sidecar-review" ~/.claude/skills/sidecar-review
```

## 구조

Rust (`src-tauri/src`, hexagonal)

- `domain.rs` — `Document`, `Block`
- `application.rs` — `ReviewService`와 포트(`DocumentRepository`, `DocumentNotifier`)
- `adapters/` — `mcp_http`(inbound), `tauri_ui`(inbound command + outbound emit), `file_repo`(outbound, 앱 데이터 폴더의 `documents.json`)
- `lib.rs` — 조립

React (`src`, Feature-Sliced Design)

- `app` → `pages/review` → `widgets/{session-list,file-list,document-view}` → `entities/document` → `shared/ui`

## 테스트

```sh
cd src-tauri && cargo gc test
```
