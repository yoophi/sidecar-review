#!/usr/bin/env python3
"""Check the local Sidecar MCP or wait for one feedback offer without claiming it."""
import argparse
import json
import sys
import time
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen

ENDPOINT = "http://127.0.0.1:7437/mcp"
FEEDBACK_TOOLS = {"push_review", "get_review", "poll_feedback", "claim_feedback", "finish_feedback"}


def rpc(method, params, timeout):
    body = {"jsonrpc": "2.0", "id": 1, "method": method, "params": params}
    request = Request(ENDPOINT, json.dumps(body).encode(), {"Content-Type": "application/json"})
    with urlopen(request, timeout=timeout) as response:
        envelope = json.load(response)
    if "error" in envelope:
        raise ValueError(envelope["error"]["message"])
    return envelope["result"]


def poll(address, after=None, wait_ms=0):
    arguments = dict(address, wait_ms=wait_ms)
    if after is not None:
        arguments["after"] = after
    result = rpc("tools/call", {"name": "poll_feedback", "arguments": arguments}, 5 + wait_ms / 1000)
    text = result["content"][0]["text"]
    if result.get("isError"):
        raise ValueError(text)
    return json.loads(text)


def check(address):
    init = rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                              "clientInfo": {"name": "sidecar-review-skill", "version": "1"}}, 3)
    if init["serverInfo"]["name"] != "sidecar":
        raise ValueError(f"{ENDPOINT}에서 Sidecar Review를 찾을 수 없습니다.")
    missing = FEEDBACK_TOOLS - {tool["name"] for tool in rpc("tools/list", {}, 3)["tools"]}
    if missing:
        raise ValueError("현재 설치본에 필요한 도구가 없습니다: " + ", ".join(sorted(missing)))
    result = {"mcp": "ready", "endpoint": ENDPOINT, "version": init["serverInfo"]["version"]}
    if address:
        offer = poll(address)
        result.update(binding="matched", request_id=offer["request_id"])
    return result


def wait(session, agent, agent_session_id):
    address = dict(session=session, agent=agent, agent_session_id=agent_session_id)
    after = None
    while True:
        try:
            offer = poll(address, after, 30000)
        except HTTPError:
            raise
        except (URLError, TimeoutError, ConnectionError):
            time.sleep(2)
            continue
        if offer["request_id"]:
            return dict(address, request_id=offer["request_id"])
        after = offer["version"]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="check the running app and optional binding, then exit")
    parser.add_argument("--session")
    parser.add_argument("--agent")
    parser.add_argument("--agent-session-id")
    args = parser.parse_args()
    address = {key: getattr(args, key) for key in ("session", "agent", "agent_session_id")}
    if not all(address.values()) and (any(value is not None for value in address.values()) or not args.check):
        parser.error("--session, --agent and --agent-session-id must be supplied together")
    try:
        result = check(address if args.session else None) if args.check else wait(**address)
        print(json.dumps(result, ensure_ascii=False), flush=True)
    except KeyboardInterrupt:
        sys.exit(130)
    except (OSError, ValueError, KeyError, TypeError) as error:
        sys.exit(f"Sidecar Review ({ENDPOINT}): {error}")
