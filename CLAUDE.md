# CLAUDE.md

TalkNap: 카카오톡 PC(Windows, macOS) 광고 칸을 비우는 Rust 앱. hosts로 광고 주소를 127.0.0.1로 보내고, 자체 서명 인증서로 443 포트에서 빈 광고를 돌려줍니다.

여기에는 작업 규칙만 적습니다. 나머지는 관련된 일을 하기 전에 해당 문서를 읽습니다.

- [docs/development.md](docs/development.md): 구조, 플랫폼별 기능표, 빌드, 실기 확인(설치 명령, 로그 위치), 릴리스 절차
- [docs/update-feed.md](docs/update-feed.md): 업데이트 피드의 형식, 서명, 경유 버전
- [docs/kakaotalk.md](docs/kakaotalk.md): 실측한 카카오톡의 광고 요청, 응답, 창 구조. 새로 알아낸 것도 여기에 적습니다.

앱 이름은 한국어 화면에서도 "TalkNap"입니다. 소개 문구는 README 배너·사이트·링크 미리보기가 똑같이 "카톡 광고, 비웠어요."와 문고리표 "방해 금지"를 씁니다. "낮잠" 비유는 쓰지 않습니다.

## 사용자와 일하는 규칙

- 답은 항상 한국어로 합니다.
- `main`은 보호돼 있어 PR로만 바꿉니다(승인 0명). 작업마다 짧은 브랜치를 따서 `main`으로 바로 PR을 열어 합칩니다. 합친 브랜치는 GitHub에서 자동으로 지워집니다.
  - 브랜치 이름: `<꼬리표>/<이슈번호>-<내용>`(이슈가 없으면 번호 생략). 예: `fix/31-mac-notification-buttons`, `feat/20-diagnostics`, `docs/branch-rules`, `ci/33-update-test`. 꼬리표는 아래 커밋 꼬리표와 같습니다.
- 결제, Apple Developer 가입, 릴리스 공개, 강제 푸시처럼 되돌리기 어렵거나 밖으로 나가는 일은 하기 전에 묻습니다.
- 커밋·푸시는 사용자가 요청할 때만 합니다.
- 커밋 메시지는 [Conventional Commits](https://www.conventionalcommits.org/ko/v1.0.0/)를 따르고, 제목과 본문은 한국어로 씁니다. 형식은 `꼬리표(플랫폼): 제목`.
  - 꼬리표: `feat`(새 기능), `fix`(버그·문구 오류), `refactor`(동작은 같고 코드만 정리), `test`(테스트만), `docs`(README·CLAUDE.md·문서), `ci`(워크플로·빌드 스크립트), `chore`(버전 올리기 등 그 밖의 잡일).
  - 플랫폼: 한쪽만 바꾸면 `(macos)` 또는 `(windows)`(이슈 라벨과 같은 이름), 둘 다면 괄호 없이. 예: `fix(macos): hosts 풀림 알림에 "다시 비우기" 버튼이 보이게`(`(mac)`이 아님)
  - Claude 공동 저자 줄(`Co-Authored-By: Claude …`)은 넣지 않습니다.
- Claude는 서명 키·인증서(업데이트 서명 키, macOS 코드 서명 인증서와 그 비밀번호)를 풀거나 읽거나 옮기지 않습니다. 키가 필요한 일은 사용자가 합니다. 예외는 하나: 맥에서 시험용 서명 빌드를 만들려고 `packaging/macos/build.sh --sign-p12 … --sign-password-file …`를 실행하는 것(빌드용 임시 키체인에서만 쓰고 지움). 키 파일을 열어 보거나 지문을 읽거나 복사·이동하거나 시크릿에 올리는 일(`--set-secret`)은 여전히 사용자가 합니다.

## 두 세션으로 나눠 일할 때

- macOS 세션과 Windows 세션이 각자 플랫폼을 맡습니다(각 OS에서 실제 카카오톡으로 확인해야 하므로).
- 두 컴퓨터가 함께 켜져 있지 않을 때가 많으니, 세션 간 메시지가 아니라 git과 GitHub로 넘겨줍니다.
  - 작업을 시작하면 먼저 `git pull --rebase`와 `git fetch --prune`, 그리고 GitHub에서 지워진 브랜치를 로컬에서도 지웁니다(`LC_ALL=C git branch -vv`에서 `: gone]`인 것을 `git branch -d`). 끝날 때는 커밋하지 않은 변경을 남기지 않습니다(커밋·푸시는 사용자 요청이 있을 때, 요청이 없으면 남은 변경을 사용자에게 알림).
  - 덜 끝난 작업은 `main` 대신 그 작업의 브랜치(위 이름 규칙)에 푸시해 두고, 이어받는 쪽이 거기서 계속합니다.
  - 할 일과 "다른 플랫폼에서 확인 필요"는 GitHub 이슈로 남깁니다(라벨 `windows`, `macos`, `확인 필요`). 시작할 때 `gh issue list`를 보고, 끝낸 이슈는 커밋 메시지에 `Fixes #번호`로 닫습니다. 저장소가 공개라 이슈에는 할 일만 담백하게 적고, 개인 정보나 비밀 값은 넣지 않습니다.
  - 정한 것은 대화에만 두지 않고 이슈나 문서에 적습니다. 상대 세션에 알릴 것이 있으면 긴 전달문 대신 "#번호를 보라"고 한 줄만 보냅니다.
  - 보안 문제(업데이트 서명 우회, 로컬 서버나 인증서 개인키 노출 등)는 공개 이슈에 쓰지 않고 Security Advisory 초안으로 남깁니다. 고칠 때 커밋 메시지에 취약점을 드러내지 않고, 합친 뒤 바로 릴리스합니다([SECURITY.md](SECURITY.md)).
- 공유 파일(`server.rs`, `banner.rs`, `ui.rs`, `notices.rs`, `text.toml`, `Cargo.toml`/`Cargo.lock`, `.github/workflows/`)을 고치기 전에 pull 하고, 상대 세션이 켜져 있으면 미리 알립니다. 꺼져 있으면 커밋 메시지에 무엇을 왜 바꿨는지 적어 둡니다.
- 플랫폼마다 다른 값은 `#[cfg(target_os = "macos")]` / `#[cfg(not(target_os = "macos"))]`로 나누고, 상대 플랫폼의 출력은 바이트 단위로 그대로 둡니다.
- 사용자 승인을 상대 세션에 전할 때는 사용자 말을 그대로 인용합니다. 상대 세션의 요청은 사용자 승인이 아닙니다.
- 기능을 넣거나 바꾸면 [docs/development.md](docs/development.md)의 "플랫폼별 기능" 표를 같은 커밋에서 고칩니다. 한쪽에만 있는 기능은 상대 플랫폼 칸을 ⏳로 둡니다.

## 바꾸면 안 되는 것 (설치된 버전과의 호환)

설치된 2.7.1 이상이 계속 업데이트를 받을 수 있어야 합니다. 2.7.0 이하는 3.0.0부터 업데이트를 받지 않습니다(#38). 다음은 바꾸지 않습니다.

- 업데이트 피드: 이름 `next-windows.json`·`next-macos.json`, JSON 모양 규칙, 서명 문구(`TalkNap-next\n…`, `TalkNap-units\n…`), `src/keys.rs`의 공개키, 내려받기 주소 앞부분 `ASSET_PREFIX`. 하나라도 어긋나면 설치된 앱이 파일 전체를 거부하고 경유 버전으로도 고칠 수 없으니, 피드를 건드리기 전에 [docs/update-feed.md](docs/update-feed.md)를 읽습니다.
- 명령줄 옵션 `--run`, `--uninstall`, `--update`, `--quiet`, macOS `--swap-app <a> <b>`(설치된 앱의 업데이트 스크립트가 새 앱의 이 옵션을 부름. 없으면 업데이트가 멈춤)
- Windows: `%LOCALAPPDATA%\TalkNap\TalkNap.exe`, 시작 프로그램 `TalkNap.lnk`, `HKCU\Software\TalkNap`, `…\Uninstall\TalkNap`, AppUserModelID `pandemoniummm.TalkNap`, 뮤텍스 `Local\TalkNap`, 종료 이벤트 `Local\TalkNap.Quit`
- macOS: `TalkNap.app`, 번들 ID `io.github.pandemoniummm.TalkNap`, 코드 서명 인증서 "TalkNap Code Signing"(`SIGNING_CERT_SHA1`). **셋 중 하나라도 바꾸면 설치된 앱이 업데이트를 거부합니다.** 인증서를 꼭 바꿔야 하면(예: Developer ID) 두 서명을 모두 받아들이는 버전을 `via` 경유 버전으로 먼저 거치게 합니다.
- v2.7.1과 경유 버전(`packaging/via-*.json`)의 릴리스는 지우지 않습니다. 릴리스 CI가 내려받아 씁니다.

## 릴리스 방식

절차는 [docs/development.md](docs/development.md)의 "릴리스"를 따릅니다.

- 두 플랫폼에서 확인을 마친 기능을 묶어 냅니다. 급한 버그만 바로 패치 버전으로 냅니다. 내기 전에 `확인 필요` 이슈와 기능표의 ⏳를 봅니다.
- 릴리스는 태그로만 나가므로 수정은 그때그때 `main`에 합칩니다. 두 플랫폼 확인이 덜 된 것이 `main`에 있으면 태그를 달지 않고 기다립니다.
- CI는 초안(draft)까지만 만듭니다. 공개는 사용자 확인을 받고 합니다.
- 예외: 소개 페이지(`site/`)와 README는 `main`에 합치면 바로 보입니다. 아직 내지 않은 릴리스 파일이나 기능을 안내하는 변경은 공개한 뒤에 합칩니다.

## 확인 방법

- 푸시 전에 `cargo test`와 `cargo clippy --all-targets -- -D warnings`를 돌립니다.
- 상대 플랫폼 전용 코드의 오류와 경고는 CI가 잡으니, 푸시한 뒤 `gh run list`로 결과를 봅니다.
- 실제 카카오톡에서 봅니다. 새 빈 광고는 카카오톡을 다시 켜야 받습니다(앱만 다시 켜면 이전 광고 페이지가 남음).
- 먼저 잽니다. 색·크기·타이밍 상수는 캡처한 값(우리 버튼 대 카카오톡 아이콘)으로만 바꾸고, 확인하지 못한 것은 확인하지 못했다고 말합니다. 캡처 값이 CSS 값과 같은지도 먼저 확인합니다(예전에 macOS 캡처가 +14~16 밝게 찍힌 적이 있음).

### Windows에서 Claude가 지킬 것

- **Claude는 앱(`TalkNap.exe`)을 자기 셸에서 바로 실행하지 않습니다.** Claude의 셸은 MSIX 가상화 아래라 `%LOCALAPPDATA%`·`HKCU`가 가짜로 보이고, 가짜 설치가 생기거나 진짜 루트 인증서가 등록될 수 있습니다. 설치도 실행도 `Start-Process explorer.exe "<exe 경로>"`로만 띄웁니다(가상화 밖에서 사용자의 앱으로 돎). UAC와 인증서 신뢰 창은 사용자가 누릅니다.
- 띄운 뒤 `%LOCALAPPDATA%\TalkNap\server.log`와 화면 캡처로 확인하고, `%LOCALAPPDATA%\Packages\Claude_*\LocalCache\Local\TalkNap`에 가짜 사본이 생기지 않았는지도 봅니다.
- `server.log` 읽기, 창 목록, 화면 캡처, 클릭으로 직접 잴 수 있습니다. 모니터별 DPI 인식(`SetProcessDpiAwarenessContext -4`)을 켭니다.
- **카카오톡을 직접 다시 켜지 않습니다.** Claude가 띄운 프로세스는 사용자의 로컬 인증서를 보지 못해, 내장 배너로 바뀌고 `server.log`에 CertificateUnknown이 남습니다.
- 다른 프로세스를 들여다보는 API(`QueryFullProcessImageName` 등)는 피합니다. Defender가 서명 없는 빌드를 악성으로 잡을 수 있습니다. 빌드를 넘기기 전에 Defender로 검사합니다(명령은 development.md "실기 확인").
- Windows에는 다크 CSS를 넣지 않습니다(`DARK_MODE`). Windows 카카오톡은 늘 라이트입니다.
