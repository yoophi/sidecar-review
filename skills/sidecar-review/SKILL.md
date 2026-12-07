---
name: sidecar-review
description: Check a newly installed or running Sidecar Review app, publish a coding session’s changes for review, and automatically start watching human feedback for the bound agent session. Use for Sidecar Review setup, code walkthroughs, or feedback requests.
---

# Sidecar Review

코딩 세션에서 바뀐 핵심을 `push_review`(sidecar MCP)로 보내면 Sidecar Review 앱에 바로 뜬다. 리뷰어는 사이드바에서 세션을 고르고, 파일 트리에서 파일을 눌러 그 파일의 블록만 본다.

## 설치·실행 직후 확인

Sidecar Review 설치·실행 또는 연결 확인 요청을 받으면 먼저 실행 중인 앱에 조회한다. 아래 명령은 이 `SKILL.md`가 있는 디렉터리에서 실행한다. 설치본에 연결한 MCP의 `initialize` 응답은 `instructions`에 스킬의 실제 절대 경로를 제공한다. macOS 기본 설치 위치는 `/Applications/Sidecar Review.app/Contents/Resources/skills/sidecar-review`다.

```sh
python3 scripts/wait_feedback.py --check
```

`mcp: ready`는 해당 앱이 응답하고 리뷰·피드백 도구를 제공한다는 뜻이다. 앱 실행 요청에서 연결이 거절되면 설치된 앱을 열고 준비 상태를 다시 확인한다. macOS에서는 `open -a "Sidecar Review"`를 쓴다. 현재 리뷰 이름과 실제 에이전트 대화 ID가 있으면 아래처럼 같은 명령에 바인딩을 전달한다.

```sh
python3 scripts/wait_feedback.py --check --session "$review" --agent "$agent" --agent-session-id "$agent_session_id"
```

`binding: matched`는 그 대화가 이 리뷰의 피드백을 조회할 수 있음을 뜻한다. 이 확인은 즉시 반환하고 어떤 요청도 선점하지 않는다. 사용자는 앱의 **피드백 기록**에서 **수신 대기 → 처리 중 → 반영 완료**와 응답을 보고 실제 왕복을 확인할 수 있다. 연결 확인만 요청받으면 기존 리뷰를 사용하고, 새 작업의 바인딩은 첫 리뷰를 게시할 때 만든다.

## 언제 보내나

- 논리적 변경 하나를 마칠 때마다 한 번씩 `push_review`한다. `work_title`에 그 변경의 짧은 이름을 적고 영향을 받는 파일의 블록을 함께 보낸다. 앱의 작업별 보기에서 이 블록들이 한 묶음이 된다. `finish_feedback`으로 변경 블록을 보낼 때도 `work_title`을 지정할 수 있다.
- 사용자가 "sidecar review", "sidecar로 표시"처럼 요청하면 그때까지의 변경을 정리해 보낸다.

## 세션

- `session`은 작업 내내 같은 값을 쓴다. 브랜치나 작업 이름이 좋다(`feat/login-retry`). 같은 `session`으로 보내면 블록이 뒤에 이어 붙는다.
- `goal`에는 작업의 목표를 사용자 언어로 한 줄 적는다. 리뷰 맨 위 제목으로 나온다. 바꾼 것을 나열하지 말고("파일 트리 + 배지 추가") 그 작업으로 이루려는 것을 쓴다("리뷰어가 파일 단위로 변경을 찾아볼 수 있게 한다"). 보낼 때마다 마지막 값으로 바뀌므로, 세션 전체의 목표를 매번 같은 문장으로 보낸다.
- 작업 순서대로 쌓인 세션이 길어졌고 사용자가 정리본을 원하면, 새 `session`에 최종 코드 기준으로 다시 올린다.

- `agent`(claude, opencode, codex 같은 에이전트 이름), `cwd`(작업 디렉터리 절대 경로), `agent_session_id`(에이전트 자신의 대화 ID, 알 때만)를 매번 함께 보낸다. 세션 목록의 ⓘ 아이콘에 나온다.

## 리뷰어의 피드백 수신

`session`은 Sidecar의 리뷰 이름이다. `agent`와 `agent_session_id`에는 이 대화를 만든 CLI의 이름과 실제 세션 ID를 기록한다. 에이전트나 작업 폴더를 옮겼으면 올바른 새 세션 ID도 함께 보낸다.

- **감시를 자동으로 시작한다.** 설치·실행 직후 기존 바인딩을 확인했거나 이 대화의 첫 `push_review`가 성공하면 즉시 아래 수신기를 호스트의 백그라운드 작업으로 실행한다. 사용자의 별도 “피드백 확인” 입력은 필요 없다. 같은 리뷰·에이전트·대화 ID의 수신기가 이미 대기 중이면 그 작업 핸들을 재사용한다.

  ```sh
  python3 scripts/wait_feedback.py --session "$review" --agent "$agent" --agent-session-id "$agent_session_id"
  ```

- 수신기를 현재 대화의 작업으로 유지하고 다른 작업을 계속한다. 호스트가 백그라운드 완료 알림을 지원하면 이 대화로 받는다. 알림을 지원하지 않는 호스트에서는 작업 경계와 턴 종료 전에 같은 핸들의 출력을 회수한다. 유휴 롱 폴링과 앱 재시작 후 재접속은 수신기 자체가 담당한다.
- 수신기는 요청 ID 하나를 출력하고 종료한다. 처리 후 `finish_feedback`이 성공하거나 다른 수신자가 이미 선점했으면 **곧바로 다음 수신기를 시작**한다. 완료 보고만 유실되면 같은 ID로 완료를 확인한 뒤 다시 대기한다. 사용자가 감시를 중지하거나 바인딩을 바꾸거나 대화를 종료하면 이전 작업 핸들을 정리한다. 대화 종료 후에도 작업을 이어야 할 때는 앱의 **CLI 세션 재개**를 사용한다.
- `request_id`를 받으면 새로운 UUID를 `claim_id`로 보내 `claim_feedback`을 호출한다. 성공한 수신자만 응답의 여러 줄 `text`와 선택된 `file`을 같은 작업 폴더와 대화에서 처리한다. 이미 수신했다는 오류나 응답 유실이 있으면 실행을 반복하지 않는다.
- 변경 요청은 실제 작업에 반영하고 질문에는 답한다. `finish_feedback`에 같은 리뷰·에이전트·세션·요청·수신 ID, `status: "applied"`, `reply`, 필요한 변경 블록을 보낸다. 해당 블록을 별도로 `push_review`하지 않는다. 완료 응답만 유실되면 같은 완료 호출을 재전송한다. 실패는 `failed`, 실행 여부를 확인할 수 없으면 `uncertain`과 이유를 보낸다.
- 입력 첫 줄이 `Sidecar Review session:`이면 사용자가 복사한 수동 피드백이다. 복사문의 바인딩으로 `get_review`를 호출하고 현재 대화가 일치하는지 확인한다. 반영할 때 `push_review`에 반환된 `origin`을 `expected_origin`으로 지정한다. 바인딩이 변경되면 리뷰어에게 대상을 확인한다.

## 블록

핵심만 보낸다. 로직을 담은 몇 줄만 남기고 import, 보일러플레이트, 포맷 변경, 관련 없는 주변 코드는 뺀다. 설명 문단은 쓰지 않고, `title`은 그 블록이 다루는 함수나 동작을 한 줄로 적는다.

| type | 필드 | 쓰는 때 |
|---|---|---|
| `diff` | `file`, `before`, `after`, `mermaid` | 고친 코드. 새 코드면 `before`를, 지운 코드면 `after`를 뺀다 |
| `code` | `file`, `code`, `mermaid` | 새 파일의 핵심, 또는 바뀌지 않았지만 리뷰에 필요한 코드 |
| `mermaid` | `source` | 여러 파일에 걸친 전체 흐름 |
| `html` | `html` | 차트, 화면 before/after 스크린샷 |

- `file`은 저장소 기준 상대 경로로, 같은 파일이면 블록마다 똑같이 쓴다. 앱이 이 값으로 디렉터리 트리를 만들고 블록을 묶는다.
- `before`와 `after`는 같은 구간을 잘라 온다. 구간이 어긋나면 diff가 엉뚱한 줄을 가리킨다.

## 차트 규칙

모든 `diff`·`code` 블록에 그 코드를 가장 잘 설명하는 Mermaid 차트를 `mermaid` 필드로 붙인다. 차트는 같은 블록 안에서 코드 위에 그려진다. 필드 한 줄 추가나 문구 수정처럼 차트 없이도 명백한 경우에만 뺀다.

- 분기와 데이터 흐름은 `flowchart`, 주체 사이에 오가는 호출은 `sequenceDiagram`, 상태 변화는 `stateDiagram-v2`.
- 그림 하나로 답할 리뷰 질문을 먼저 고른다. 블록 제목에 변경의 효과를 쓰고, 그 답을 따라가는 데 필요한 노드와 연결만 남긴다. 여러 파일에 걸친 같은 흐름은 독립 `mermaid` 블록 한 곳에 그린다.
- 분기에는 코드에 있는 조건과 결과를, 호출에는 실제 주체와 메시지 순서를, 상태 전이에는 전이를 일으키는 이벤트를 적는다. 순서도는 좁은 리뷰 창에 맞게 위에서 아래로 배치한다.
- 변경의 핵심인 순서도 노드 한두 개에 `:::reviewFocus`를 붙일 수 있다. 제목과 라벨만 읽어도 강조 이유가 드러나게 한다. 시퀀스에서는 중요한 조건을 `alt` 또는 `opt`로 묶는다.
- 더 복잡한 그림은 [diagram-design의 유형별 예시](https://github.com/cathrynlavery/diagram-design/tree/main/skills/diagram-design/references)를 참고한다. 리뷰에는 수정 가능한 Mermaid 원문을 보낸다.
- 괄호, 따옴표, 콜론이 들어간 라벨은 `["..."]`로 감싼다. 문법이 틀리면 차트 자리에 오류 문구가 나온다.

## HTML 블록

- 자체 완결 HTML이어야 한다. sandbox iframe 안에서 돌고 높이는 420px 고정이다.
- 스크린샷은 `data:` URI로 넣는다. 본문이 커서 도구 호출로 보내기 어려우면 같은 엔드포인트에 JSON-RPC로 직접 POST한다(요청 하나에 약 2MB까지). `Origin` 헤더가 붙으면 서버가 거부한다.

```sh
curl -s http://127.0.0.1:7437/mcp -H 'Content-Type: application/json' -d @request.json
# request.json: {"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"push_review","arguments":{...}}}
```

## 지킬 것

- 비밀값, 토큰, 개인정보가 든 코드는 보내지 않는다.
- 바뀌지 않은 것을 바뀐 것처럼 꾸미지 않는다. 변경이 없으면 `title`에 "변경 없음"이라고 쓴다.
- `push_review`가 보이지 않으면 위 준비 상태 확인으로 앱 실행 여부와 설치본의 도구 목록을 확인한다. Claude Code의 MCP 연결 명령은 `claude mcp add --transport http sidecar http://127.0.0.1:7437/mcp`

## 예

```json
{
  "session": "feat/login-retry",
  "goal": "로그인 실패 시 재시도 횟수 제한",
  "blocks": [
    {
      "type": "diff",
      "title": "실패가 5회를 넘으면 인증 전에 잠근다",
      "file": "src/auth.ts",
      "before": "return verify(user, pw);",
      "after": "if (user.tries > 5) throw new Locked();\nreturn verify(user, pw);",
      "mermaid": "flowchart TD\n  Q{\"tries > 5\"}:::reviewFocus\n  Q -- 예 --> X[Locked]\n  Q -- 아니오 --> V[verify]"
    }
  ]
}
```
