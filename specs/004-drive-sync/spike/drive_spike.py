#!/usr/bin/env python3
"""Checks with a real Google account what the design of feature 004 assumes.

    drive_spike.py setup             ask for two OAuth clients, sign in three times
    drive_spike.py test [--only N]   run checks 1-4 (5 only with --only 5)
    drive_spike.py cleanup           trash the test folder, forget the keychain items

See research.md "시험용 스크립트". Only the Python standard library is used.
Client values and tokens live in the macOS keychain (service tooktak-drive-spike) and are
never printed, written to a file, or passed as a command argument.
"""

import base64
import getpass
import hashlib
import http.server
import json
import secrets
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

SERVICE = "tooktak-drive-spike"
SCOPE = "https://www.googleapis.com/auth/drive.file"
AUTH = "https://accounts.google.com/o/oauth2/v2/auth"
TOKEN = "https://oauth2.googleapis.com/token"
API = "https://www.googleapis.com/drive/v3/files"
UPLOAD = "https://www.googleapis.com/upload/drive/v3/files"
FOLDER = "application/vnd.google-apps.folder"
# Keychain accounts: two clients, three sign-ins, and what the checks made.
ACCOUNTS = ["client1", "client2", "token-a", "token-b", "token-c", "state"]


def keychain_set(account, value):
    """Stores a value. The command goes through standard input, not the argument list."""
    quoted = value.replace("\\", "\\\\").replace('"', '\\"')
    command = f'add-generic-password -U -s "{SERVICE}" -a "{account}" -w "{quoted}"\n'
    ran = subprocess.run(["security", "-i"], input=command, text=True, capture_output=True)
    if ran.returncode != 0:
        sys.exit(f"키체인에 쓸 수 없음 ({account})")


def keychain_get(account):
    ran = subprocess.run(
        ["security", "find-generic-password", "-s", SERVICE, "-a", account, "-w"],
        text=True,
        capture_output=True,
    )
    return ran.stdout.strip() if ran.returncode == 0 else None


def keychain_forget(account):
    subprocess.run(
        ["security", "delete-generic-password", "-s", SERVICE, "-a", account],
        capture_output=True,
    )


def need(account):
    value = keychain_get(account)
    if value is None:
        sys.exit(f"키체인에 {account} 항목이 없음: 먼저 setup을 실행함")
    return value


def post_form(url, fields):
    body = urllib.parse.urlencode(fields).encode()
    try:
        with urllib.request.urlopen(urllib.request.Request(url, data=body)) as response:
            return response.status, json.load(response)
    except urllib.error.HTTPError as error:
        return error.code, json.loads(error.read() or b"{}")


def sign_in(client, label):
    """Authorization-code flow with PKCE, returning to a port on 127.0.0.1."""
    verifier = secrets.token_urlsafe(48)
    digest = hashlib.sha256(verifier.encode()).digest()
    challenge = base64.urlsafe_b64encode(digest).rstrip(b"=").decode()
    state = secrets.token_urlsafe(16)
    got = {}

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            query = urllib.parse.parse_qs(urllib.parse.urlparse(self.path).query)
            if self.path.startswith("/start"):
                self.send_response(302)
                self.send_header("Location", consent)
                self.end_headers()
                return
            if query.get("state", [""])[0] == state:
                got.update({key: values[0] for key, values in query.items()})
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.end_headers()
            self.wfile.write("<p>시험용 로그인을 받음. 이 창을 닫아도 됨</p>".encode())

        def log_message(self, *_):
            pass

    server = http.server.HTTPServer(("127.0.0.1", 0), Handler)
    redirect = f"http://127.0.0.1:{server.server_port}"
    consent = AUTH + "?" + urllib.parse.urlencode(
        {
            "client_id": client["id"],
            "redirect_uri": redirect,
            "response_type": "code",
            "scope": SCOPE,
            "code_challenge": challenge,
            "code_challenge_method": "S256",
            "state": state,
            "access_type": "offline",
            "prompt": "consent",
        }
    )
    print(f"[{label}] 브라우저에서 로그인함: {redirect}/start")
    subprocess.run(["open", f"{redirect}/start"], capture_output=True)
    server.timeout = 1
    deadline = time.time() + 300
    while "code" not in got and "error" not in got and time.time() < deadline:
        server.handle_request()
    server.server_close()
    if "code" not in got:
        sys.exit(f"[{label}] 로그인을 마치지 못함: {got.get('error', '시간 초과')}")
    status, body = post_form(
        TOKEN,
        {
            "grant_type": "authorization_code",
            "code": got["code"],
            "client_id": client["id"],
            "client_secret": client["secret"],
            "redirect_uri": redirect,
            "code_verifier": verifier,
        },
    )
    if status != 200 or "refresh_token" not in body:
        sys.exit(f"[{label}] 토큰을 받지 못함: {body.get('error', status)}")
    return body["refresh_token"]


def access(client_account, token_account):
    client = json.loads(need(client_account))
    status, body = post_form(
        TOKEN,
        {
            "grant_type": "refresh_token",
            "refresh_token": need(token_account),
            "client_id": client["id"],
            "client_secret": client["secret"],
        },
    )
    if status != 200:
        return None, f"{body.get('error', status)}: {body.get('error_description', '')}"
    return body["access_token"], None


def call(token, method, url, query=None, body=None, kind="application/json"):
    if query:
        url += "?" + urllib.parse.urlencode(query)
    if isinstance(body, dict):
        body = json.dumps(body).encode()
    request = urllib.request.Request(url, data=body, method=method)
    request.add_header("Authorization", f"Bearer {token}")
    if body is not None:
        request.add_header("Content-Type", kind)
    try:
        with urllib.request.urlopen(request) as response:
            raw = response.read()
            return response.status, json.loads(raw) if raw else {}
    except urllib.error.HTTPError as error:
        raw = error.read()
        try:
            return error.code, json.loads(raw)
        except ValueError:
            return error.code, {}


def upload(token, name, parent, content):
    boundary = "tooktak-spike-" + secrets.token_hex(8)
    meta = json.dumps({"name": name, "parents": [parent]})
    body = (
        f"--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{meta}\r\n"
        f"--{boundary}\r\nContent-Type: application/octet-stream\r\n\r\n"
    ).encode() + content + f"\r\n--{boundary}--\r\n".encode()
    return call(
        token,
        "POST",
        UPLOAD,
        {"uploadType": "multipart", "fields": "id"},
        body,
        f"multipart/related; boundary={boundary}",
    )


def listing(token, folder):
    return call(
        token,
        "GET",
        API,
        {
            "q": f"'{folder}' in parents and trashed = false",
            "fields": "files(id,name,sha256Checksum,md5Checksum,modifiedTime,createdTime)",
            "pageSize": "100",
        },
    )


def load_state():
    return json.loads(keychain_get("state") or "{}")


def setup():
    print("Google Cloud에서 만든 데스크톱 앱 클라이언트 둘의 값을 입력함 (키체인에만 보관함)")
    for account, label in [("client1", "클라이언트 1"), ("client2", "클라이언트 2 (시험 2용)")]:
        client_id = input(f"{label}의 ID: ").strip()
        secret = getpass.getpass(f"{label}의 보안 비밀 (입력이 보이지 않음): ").strip()
        if not client_id or not secret:
            sys.exit("ID와 보안 비밀이 모두 필요함")
        keychain_set(account, json.dumps({"id": client_id, "secret": secret}))
    first = json.loads(need("client1"))
    second = json.loads(need("client2"))
    keychain_set("token-a", sign_in(first, "1/3 클라이언트 1, 첫 번째 로그인"))
    keychain_set("token-b", sign_in(first, "2/3 클라이언트 1, 두 번째 로그인"))
    keychain_set("token-c", sign_in(second, "3/3 클라이언트 2"))
    keychain_set("state", json.dumps({"signed_in": int(time.time())}))
    print("준비를 마침: 이어서 test를 실행함")


def prepare(token_a):
    """Makes the test folder and one file with the first sign-in."""
    state = load_state()
    if "folder" in state:
        return state
    name = "tooktak-spike-" + secrets.token_hex(4)
    status, folder = call(token_a, "POST", API, {"fields": "id"}, {"name": name, "mimeType": FOLDER})
    if status != 200:
        sys.exit(f"시험 폴더를 만들 수 없음 (HTTP {status}): {folder.get('error', {}).get('message', '')}")
    status, made = upload(token_a, "probe.md", folder["id"], b"---\ntitle: probe\n---\n")
    if status != 200:
        sys.exit(f"시험 파일을 올릴 수 없음 (HTTP {status})")
    state.update({"folder": folder["id"], "folder_name": name, "file": made["id"]})
    keychain_set("state", json.dumps(state))
    return state


def sees(token, state):
    status, found = listing(token, state["folder"])
    ids = [item["id"] for item in found.get("files", [])] if status == 200 else []
    return state["file"] in ids, f"HTTP {status}, 파일 {len(ids)}개"


def check_1(tokens, state):
    ok, note = sees(tokens["b"], state)
    return ok, f"같은 클라이언트의 두 번째 로그인: {note}"


def check_2(tokens, state):
    ok, note = sees(tokens["c"], state)
    return ok, f"같은 프로젝트의 다른 클라이언트: {note}"


def check_3(tokens, state):
    status, found = listing(tokens["a"], state["folder"])
    probe = next((item for item in found.get("files", []) if item["id"] == state["file"]), {})
    expected = hashlib.sha256(b"---\ntitle: probe\n---\n").hexdigest()
    fields = [name for name in ("sha256Checksum", "md5Checksum", "modifiedTime") if name in probe]
    matches = probe.get("sha256Checksum") == expected
    return matches and "modifiedTime" in probe, f"받은 항목: {', '.join(fields) or '없음'}, SHA-256 일치: {matches}"


def check_4(tokens, state):
    for content in (b"one", b"two"):
        status, _ = upload(tokens["a"], "same-name.md", state["folder"], content)
        if status != 200:
            return False, f"올리기 실패 (HTTP {status})"
    status, found = listing(tokens["a"], state["folder"])
    same = [item for item in found.get("files", []) if item["name"] == "same-name.md"]
    return len(same) >= 2, f"이름이 같은 파일 {len(same)}개가 목록에 나옴"


def check_5(_tokens, state):
    token, error = access("client1", "token-a")
    days = (time.time() - state.get("signed_in", time.time())) / 86400
    if token is None:
        return False, f"로그인한 지 {days:.1f}일: 토큰이 거부됨 ({error})"
    ok, note = sees(token, state)
    return ok and days >= 8, f"로그인한 지 {days:.1f}일: {note}" + ("" if days >= 8 else " (8일이 지나지 않음)")


CHECKS = {
    1: ("같은 클라이언트의 두 번째 로그인이 첫 번째 로그인이 올린 파일을 봄", check_1),
    2: ("같은 프로젝트의 다른 클라이언트가 그 파일을 봄", check_2),
    3: ("목록이 내용 해시와 수정 시각을 돌려줌", check_3),
    4: ("한 폴더에 이름이 같은 파일 둘이 생기고 목록에 둘 다 나옴", check_4),
    5: ("로그인한 지 8일 뒤에도 같은 토큰으로 목록을 읽음", check_5),
}


def test(only):
    numbers = [only] if only else [1, 2, 3, 4]
    tokens = {}
    for key, client in (("a", "client1"), ("b", "client1"), ("c", "client2")):
        token, error = access(client, f"token-{key}")
        if token is None:
            sys.exit(f"token-{key}로 로그인할 수 없음: {error}")
        tokens[key] = token
    state = prepare(tokens["a"])
    print(f"시험 폴더: {state['folder_name']}")
    print("| 시험 | 확인하는 것 | 결과 | 비고 |")
    print("|---|---|---|---|")
    for number in numbers:
        title, check = CHECKS[number]
        ok, note = check(tokens, state)
        print(f"| {number} | {title} | {'됨' if ok else '안 됨'} | {note} |")


def cleanup():
    state = load_state()
    if "folder" in state:
        token, error = access("client1", "token-a")
        if token is None:
            print(f"Drive의 시험 폴더를 지우지 못함 ({error}): drive.google.com에서 {state['folder_name']} 폴더를 직접 지움")
        else:
            status, _ = call(token, "PATCH", f"{API}/{state['folder']}", {"fields": "id"}, {"trashed": True})
            print(f"Drive의 시험 폴더 {state['folder_name']}을(를) 휴지통으로 옮김 (HTTP {status})")
    for account in ACCOUNTS:
        keychain_forget(account)
    print("키체인의 시험 항목을 지움")


def main():
    args = sys.argv[1:]
    if args == ["setup"]:
        setup()
    elif args[:1] == ["test"] and (len(args) == 1 or (len(args) == 3 and args[1] == "--only" and args[2] in "12345")):
        test(int(args[2]) if len(args) == 3 else None)
    elif args == ["cleanup"]:
        cleanup()
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
