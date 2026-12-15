# 개발 문서

사용 방법은 [README](../README.md)를 보세요. 이 문서는 빌드와 릴리스를 다룹니다.

## 구조

Rust 하나로 두 플랫폼을 만듭니다.

| 경로 | 내용 |
|---|---|
| `src/` | 공통: 로컬 HTTPS 서버(`server.rs`), 빈 광고(`banner.rs`), 인증서(`certs.rs`), hosts(`hosts.rs`), 설정 단계(`setup.rs`), 업데이트(`feed.rs`, `updater.rs`), 트레이·메뉴 막대(`ui.rs`), 사용자에게 보이는 모든 문구(`notices.rs`) |
| `src/platform/` | `windows.rs`(설치·레지스트리·UAC·인증서 저장소), `macos.rs`(앱 번들·키체인·LaunchAgent) |
| `packaging/` | `windows/build.ps1`(`dist/TalkNap.exe`), `macos/build.sh`(`TalkNap.app` 번들·서명·`dist/TalkNap.dmg`), `macos/Info.plist` |
| `tools/` | 업데이트 정보 만들기·서명(`feed-sign/`, Ed25519), macOS 코드 서명 인증서(`new-macos-signing-cert.sh`), 이 PC에 남은 옛 이름 흔적 찾기(`find-old-traces.ps1`, 읽기만 함), 업데이트 리허설용 시험 키(`test-feed/`) |
| `packaging/bridge/` | 옛 버전이 읽는 브릿지 파일: `latest-*.json`(2.5.1 이하, 2.5.2 브릿지 버전)과 `update-*.json`(2.5.2, 2.6.0 브릿지 버전), `feed-*.json`(2.6.0~2.7.0, 2.7.1 브릿지 버전, 공개 뒤 커밋), 해시 파일 `SHA256SUMS`. 고치지 않음 |
| `packaging/via-*.json` | `next-*.json`에 넣을 경유 버전 목록(`below`·`version`·`url`·`size`·`sha256`). 처음엔 빈 목록 `[]` |
| `assets/` | 아이콘 원본: 앱 아이콘(`icon.svg`), 선 아이콘(`icon-line.svg`, 사이드바 버튼과 트레이 모양) |
| `tools/icon-gen/` | `icon.svg`에서 `packaging/windows/app.ico`, `packaging/macos/AppIcon.icns`, `assets/icon-256.png`을, `dmg-background.svg`에서 dmg 창 배경(`packaging/macos/dmg-background*.png`)을 만드는 도구 |
| `ad-units/` | 빈 광고를 줄 하단 배너의 광고 자리 ID(플랫폼별). 앱에 들어가고 업데이트 정보에도 서명해 실음 |
| `docs/update-feed.md` | 업데이트 정보 형식과 서명 |
| `site/` | 소개·다운로드 페이지(GitHub Pages, `.github/workflows/pages.yml`이 main에서 배포) |
| `docs/kakaotalk.md` | 카카오톡의 광고 요청·응답·창 구조(실측) |
| `VERSION` | 두 플랫폼 공통 버전 (`Cargo.toml`의 `version`과 같게) |

### 빈 광고 (`banner.rs`)

- 카카오톡은 `serv.ds.kakao.com/sdk/banner`에 광고 목록(JSON)을 요청하고, 첫 광고의 HTML을 하단 웹뷰에 그립니다.
- 빈 목록을 주면 카카오톡이 내장 배너로 바꿔 버리므로, 배경색만 칠한 "광고" 하나를 돌려줍니다.
- Windows 카카오톡은 더 깐깐합니다.
  - `status`, `id`, 광고의 `content`와 `events`가 있어야 받아들입니다([kakaotalk.md](kakaotalk.md#응답)). 이벤트 링크는 모두 로컬 서버(`/ev/*`, 204)를 가리킵니다.
  - WebView2로 `ReadyToListen`을 보내고 `AdLoaded {result:true}` 응답을 기다립니다. 없으면 실패로 보고 대체 배너를 띄웁니다.
- 사이드바 부분의 폭은 페이지가 직접 계산합니다: `광고 칸 높이 × SIDEBAR_PER_SLOT`(Windows 122/188, macOS 78/100). Windows 웹뷰의 CSS 픽셀은 카카오톡 배율을 따라가지 않지만, 사이드바와 광고 칸은 함께 커지기 때문입니다.
- 사이드바 부분에 메뉴 버튼을 그립니다. 누르면 `/talknap/menu?t=<토큰>`을 요청하고, 앱이 커서 위치에 메뉴를 띄웁니다. 토큰은 처음 한 번 만들어 저장합니다(Windows는 레지스트리 `MenuToken`).
- 버튼은 카카오톡 메인 창이 앞에 있지 않으면 흐려집니다(채팅방·설정 창이 앞이어도). 웹뷰는 창 상태를 모르므로 앱이 알아내고, 빈 광고가 `/talknap/state?t=<토큰>`에 SSE 연결 하나를 열어 상태가 바뀔 때 받습니다(`server::set_kakao_active`). 서버는 옛 경로 `/kakaoadhide/menu`, `/kakaoadhide/state`도 계속 받습니다(이미 받아 둔 옛 광고 페이지용. 정리 버전에서 지움).
  - Windows: 포그라운드 변경 이벤트(`SetWinEventHook`)와 메인 창의 클래스·제목.
  - macOS: 활성 앱 알림(NSWorkspace)으로 카카오톡이 앞인지 알고, 카카오톡이 앞인 동안만 0.25초마다 창 목록(`CGWindowListCopyWindowInfo`)의 맨 앞 창을 봅니다. 창 제목은 화면 기록 권한이 있어야 보이므로, 빈 광고가 SSE 주소에 붙여 보내는 광고 칸 폭(`&w=`, 메인 창 폭과 같음)으로 메인 창을 찾습니다.
- 테스트가 빈 광고에 외부 요청이 없는지 확인합니다(메뉴 버튼의 로컬 요청과 상태 스트림, 두 로컬 주소만 허용).
- 광고 자리는 요청의 `id`로 구분합니다(`server.log`에 `[DAN-…]`로 남음). Windows는 하단 배너(`ad-units/windows.txt`)에만 빈 광고를 주고, 다른 자리(트레이 근처 팝업 등)에는 빈 목록을 줘서 뜨지 않게 합니다. 카카오톡 업데이트로 하단 배너 `id`가 바뀌면 내장 배너가 다시 보이니, 로그를 보고 목록에 추가하고 `units` 워크플로로 업데이트 정보에 실어 보냅니다([update-feed.md](update-feed.md#광고-자리-id-목록)). macOS는 아직 모든 자리에 빈 광고를 줍니다.

## 플랫폼별 기능

한쪽 플랫폼에서 기능을 넣거나 바꾸면 이 표도 고칩니다. 릴리스 노트를 쓸 때 이 표를 봅니다. ✅ 됨, ⏳ 아직, ➖ 해당 없음.

| 기능 | Windows | macOS | 비고 |
|---|---|---|---|
| 하단 광고 칸 비우기 | ✅ | ✅ | |
| 다른 광고 자리(팝업 등) 막기 | ✅ | ⏳ | macOS는 모든 자리에 빈 광고를 줌(다른 자리 요청을 아직 못 봄) |
| 하단 배너 ID를 업데이트 정보로 받기 | ✅ | ⏳ | macOS는 모든 자리에 빈 광고를 주니 아직 필요 없음 |
| 빈 광고 칸의 메뉴 버튼 | ✅ | ✅ | |
| 카카오톡 비활성일 때 버튼 흐리게 | ✅ | ✅ | 메인 창이 앞일 때만 진함(채팅방·설정 창이 앞이면 흐림) |
| 버튼 모양 | 위아래 윤곽선 | 위 채움, 아래 윤곽선 | 각 카카오톡 아이콘 모양에 맞춤 |
| 다크 모드 | ➖ | ✅ | Windows 카카오톡에 다크 모드가 없음 |
| 알릴 일은 시스템 알림으로 | ✅ | ✅ | 알림을 못 띄우면(권한 거절 등) 대화상자. 제거 확인·오류는 늘 대화상자. macOS 알림 버튼은 시작할 때 등록한 묶음(`notices::BUTTON_SETS`)만 보이고, 마우스를 올리면 "옵션" 아래에 나옴 |
| 대화상자 버튼에 할 일 이름(시작·계속·나중에 등) | ✅ | ✅ | Windows는 작업 대화상자(공용 컨트롤 6, exe 매니페스트) |
| 켜져 있을 때 다시 실행하면 답하기 | ✅ | ✅ | 광고 칸을 아직 비우지 않았으면 다시 묻고, hosts가 풀렸으면 "광고 차단이 풀렸습니다"(다시 비우기), 아니면 "이미 켜져 있습니다" 알림. macOS는 Finder 등으로 다시 열면 `Event::Reopen`, 다른 위치의 사본이나 `open -n`이면 분산 알림 |
| 답하지 않는 다른 사본이 켜져 있으면 끌지 묻기 | ✅ | ✅ | Windows: 다른 위치의 exe는 설치로 처리(켜진 쪽을 끄고 바꿔 끼움)하니, 설치된 앱을 다시 실행했는데 켜진 쪽이 3초 안에 답하지 않으면(`Local\TalkNap.Answered`, 얼어 있음) "TalkNap이 응답하지 않음"과 [끄고 다시 켜기]. 켜진 쪽은 잠금을 잡을 때 데이터 폴더의 `instance`에 pid와 시작 시각을 적고, 끌 때 둘이 맞는지 봄(맞지 않으면 안내만). 실기 확인: 일시정지한 사본. macOS: 손으로 실행했는데 잠금을 다른 사본이 잡고 있고 그 사본이 답하지 않으면(옛 KakaoAdHide, 멈춘 사본, 답하기 전 버전) "다른 곳에서 실행 중"과 그 앱 위치, [끄고 이 앱 켜기]. 위치를 모르면 안내만. 로그인할 때(`--run`)는 묻지 않음. macOS는 켜진 쪽이 다시 실행 신호를 받으면 데이터 폴더의 `answered`를 고쳐 쓰고, 새 사본은 3초 기다림. 실기 확인: 다운로드 폴더의 2.6.0, 멈춘(SIGSTOP) 사본, 위치 모르는 옛 잠금 (#18) |
| server.log에 시작·업데이트·설정·패닉 기록 | ✅ | ✅ | 시작(버전, OS, 로그인 실행), 업데이트 확인·받기·검증, 광고 칸 준비 결과, 패닉 메시지와 위치 |
| 트레이 / 메뉴 막대 아이콘 | ✅ | ✅ | |
| hosts가 풀리면 알림으로 다시 비우기 | ✅ | ✅ | Windows는 hosts 폴더 변경·네트워크 변경·절전 해제 때 바로, macOS는 hosts 파일 변경(kqueue)·주소 변경(라우팅 소켓)·절전 해제 때 바로, 둘 다 10분마다도 확인. 알림이나 [다시 비우기]를 누르면 관리자 권한을 묻고 다시 씀. 권한을 거절하면 "광고 칸 비우기 실패" |
| 업데이트 확인·설치 | ✅ | ✅ | |
| 경유 피드(`next-*.json`) | ⏳ | ⏳ | 2.7.1. 앱이 `next-*.json`만 읽고 `below` 경유 규칙을 따름. Windows·macOS 모두 시험 빌드 리허설(2.7.0 → 경유 2.7.1 → 2.7.2, "업데이트 리허설") 통과. 공개 릴리스로 실기 확인 뒤 ✅ |
| 새 버전을 알림 버튼으로 묻기 | ✅ | ✅ | 알림이나 [업데이트]를 누르면 바로 설치 |
| 설치·업데이트 후 TalkNap 다시 실행 | ✅ | ✅ | |
| 이름이 바뀐 앱(TalkNap)으로 업데이트 | ✅ | ✅ | 2.6.0 앱이 새 피드를 읽고 `TalkNap.exe`·`TalkNap.dmg`를 받음(릴리스 CI가 2.6.0 앱의 `--verify-update`로 증명). Windows(2.7.0, 실기 확인 전): 새 이름으로 설치하며 옛 설치를 옮기고 지움. macOS: dmg의 `TalkNap.app`을 새 번들 ID·새 인증서로 확인하고 `KakaoAdHide.app` 자리를 바꿈 |
| 옛 이름 흔적 지우기 | ✅ | ✅ | 2.7.0. Windows는 2.6.0에서 업데이트(흉내)·실행 중 직접 실행 두 경로와 각 확인 창 거절 뒤 다시 켜기로 실기 확인(알림 설정 키 `Notifications\Settings\pandemoniummm.KakaoAdHide`는 Windows가 값 하나로 되살림), macOS는 2.6.0에서 업데이트·dmg 직접 설치 두 경로로 실기 확인. Windows: 옛 설치 폴더·바로가기·레지스트리·인증서(옮긴 뒤)·hosts 줄, 시스템이 남긴 옛 이름 기록(`tools/find-old-traces.ps1`로 확인). macOS: 옛 앱·LaunchAgent·데이터 폴더·키체인 인증서·hosts 줄. 직접 내려받은 설치 파일, 최근 문서, 카카오톡 캐시, Amcache, 이벤트 로그는 지우지 않음. macOS의 "백그라운드에서 허용" 끔은 앱이 옮길 수 없음 |
| 업데이트 중 앱 자리가 비지 않게 | ➖ | ✅ | macOS: 바꿔 끼우기 스크립트가 새 앱의 `--swap-app`(APFS `renamex_np` `RENAME_SWAP`)으로 한 번에 맞바꿈. 맞바꾸지 못하면(APFS 아님 등) 예전처럼 옮겨 두고 바꿈. 옛 버전이 받은 새 앱의 `--swap-app`을 부르므로 이 옵션은 없애지 않음. 이 스크립트를 가진 버전이 다음 업데이트를 받을 때부터 적용. 시작할 때 앱 옆의 `.TalkNap.app.update-<pid>`·`.TalkNap.app.previous-<pid>`(옛 `.KakaoAdHide.app.*`도)를 그 pid의 스크립트가 끝났으면 지움(응용 프로그램 폴더의 앱만). Windows는 앱 옆에 사본을 두지 않음(받은 파일은 `%TEMP%`, 시작할 때 `cleanup_update_temp`가 지움) (#19) |
| 로그인 항목 이어 주기 | ✅ | ✅ | 2.7.0. Windows는 바로가기를 새 이름으로 바꾸고 작업 관리자에서 끈 상태가 이어지는 것, 로그아웃·로그인으로 자동 실행을 실기 확인. 제거하면 작업 관리자의 켜기/끄기 기록도 지움. macOS(로그아웃·로그인으로 실기 확인): 옛 LaunchAgent가 켜져 있었으면 새 것을 쓴 뒤 옛 것을 지움. LaunchAgent는 `open -a` 대신 앱 실행 파일을 직접 실행해 "백그라운드에서 허용"·알림에 `open`이 아니라 TalkNap으로 보임(아이콘은 팀 ID가 없어 실행 파일 모양). 앱이 launchd 작업 자체가 되므로 `AbandonProcessGroup`으로 업데이트 바꿔 끼우기 스크립트가 함께 죽지 않게 함. Windows: 시작 프로그램 바로가기를 새 이름으로 다시 만들고, 작업 관리자에서 끈 것도 옮김 |
| 로그인 항목의 백그라운드 활동 알림 안내 | ➖ | ✅ | macOS가 로그인 항목을 보고 띄우는 "백그라운드 활동" 알림은 문구를 바꿀 수 없어, 처음 설치할 때 첫 실행 창(로그인 항목을 넣었을 때만)과 메뉴에서 "로그인할 때 실행"을 켤 때 알림으로 무슨 항목인지 알림. 첫 실행 창은 맥 전용 본문(긴 문장으로 넓은 창, 주소는 한 줄에 하나). 끄고 다시 켜면 macOS는 알림을 다시 띄우지 않음(실기 확인) (#32) |
| 응용 프로그램 폴더로 옮기기 창에 지금 위치 | ➖ | ✅ | "지금 디스크 이미지(TalkNap 2.7.1)에서 실행 중입니다." 디스크 이미지(`hdiutil info`)·외장 디스크·다운로드·데스크탑·문서 폴더, 그 밖은 경로. App Translocation으로 옮겨져 실행되면 원래 위치를 물어봄(`SecTranslocateCreateOriginalPathForURL`, 격리 표시를 붙인 dmg로 실기 확인) (#32) |
| 직접 실행할 때 카카오톡 켜기(꺼져 있으면, 새 빈 광고 받기) | ✅ | ✅ | 로그인할 때는 카카오톡 자체 설정을 따름. 이미 켜져 있으면 다시 켜지 않음 |
| 메뉴에서 카카오톡 다시 시작(새 빈 광고 받기) | ✅ | ✅ | Windows는 카카오톡 프로세스를 끝내고 다시 켬(창을 닫으면 트레이로 숨기만 함) |

## 아이콘

`assets/icon.svg`를 고친 뒤 아이콘 파일을 다시 만듭니다(결과물은 커밋합니다. 앱 빌드에는 이 도구가 필요 없습니다).

```bash
cargo run --release --manifest-path tools/icon-gen/Cargo.toml
```

소개 페이지(`site/`)는 `icon.svg`와 `icon-256.png` 사본을 씁니다. 아이콘을 바꾸면 `site/`에도 복사합니다.

사이드바 버튼(`banner.rs`)과 트레이 아이콘(`ui.rs`의 `icon_rgba`)은 `assets/icon-line.svg`와 같은 모양을 코드로 그립니다. 모양을 바꾸면 셋을 함께 고칩니다.

## 빌드

```bash
cargo test                       # 공통 테스트
packaging/macos/build.sh --dmg   # macOS: target/TalkNap.app, dist/TalkNap.dmg
```

```powershell
powershell -ExecutionPolicy Bypass -File packaging\windows\build.ps1   # Windows: dist\TalkNap.exe
```

질문·오류 창을 모두 차례로 띄워 문구와 버튼을 볼 때는 `cargo run --example dialogs`(제목에 든 말로 고르기: `-- 업데이트`)를 씁니다. 앱과 같은 코드로 창만 띄우고, 설치나 설정은 하지 않습니다. `-- --shots <폴더>`는 창마다 따로 띄워 캡처하고 닫습니다(Windows는 창만, macOS는 화면 전체). 창 문구가 있는 파일(`notices.rs`, `ui.rs`, `platform/`)을 바꾼 PR에서는 `dialogs` 워크플로가 두 플랫폼 캡처를 Actions 결과 파일(`dialogs-Windows`, `dialogs-macOS`)로 올립니다. 필수 검사가 아니라 머지를 막지 않습니다.

macOS에서 그냥 빌드하면 ad-hoc 서명이라 릴리스 앱과 서로 업데이트할 수 없습니다. 릴리스 인증서로 서명하려면 `--sign-p12 ~/.keys/talknap-macos-signing.p12 --sign-password-file ~/.keys/talknap-macos-signing.password`를 붙입니다.

### 업데이트 리허설 (`test-feed`)

공개 릴리스와 업데이트 서명 키 없이 업데이트 경로(`next-*.json`, `below` 경유 규칙, 내려받기, 바꿔 끼우기)를 실기로 돌려 봅니다(#58).

- `--features test-feed`로 빌드한 앱은 피드와 내려받기를 빌드할 때 정한 로컬 서버(`TALKNAP_TEST_FEED`, 예 `http://127.0.0.1:8765/`)에서만 받고, 시험 키(`tools/test-feed/test-key.pk8`, 저장소에 공개)만 믿습니다. 진짜 피드는 받지 않고, 릴리스 빌드는 시험 키를 믿지 않습니다(`feed.rs`의 `release_keys` 테스트).
- 서버 폴더는 릴리스 주소처럼 둡니다: `releases/latest/download/next-windows.json`, `releases/download/v<버전>/TalkNap.exe`.

Windows 예(2.7.0 → 경유 2.7.1 → 최신 2.7.2):

```bash
export TALKNAP_TEST_FEED=http://127.0.0.1:8765/
for v in 2.7.0 2.7.1 2.7.2; do   # 버전마다 빌드해 따로 복사
  TALKNAP_VERSION=$v cargo build --release --features test-feed --target-dir target/test-feed
done
# via.json: [{"below":"2.7.1","version":"2.7.1","url":"http://127.0.0.1:8765/releases/download/v2.7.1/TalkNap.exe","size":…,"sha256":"…"}]
cargo run --manifest-path tools/feed-sign/Cargo.toml --features test-feed -- next <2.7.2 exe> 2.7.2 v2.7.2 windows <서버>/releases/latest/download/next-windows.json --via via.json --key-file tools/test-feed/test-key.pk8
python -m http.server 8765 --bind 127.0.0.1 --directory <서버>
```

1. 시험 2.7.0을 설치합니다(실행 중인 TalkNap을 바꿔 끼움).
2. 1분 뒤 확인에서 2.7.1 알림 → [업데이트] → 2.7.1이 뜨고 다시 1분 뒤 2.7.2 알림 → [업데이트] → 2.7.2. 메뉴의 업데이트 확인으로 앞당길 수 있습니다.
3. `server.log`의 `update check: … available`과 `started`로 확인합니다.
4. 끝나면 보통 빌드(`target\release\TalkNap.exe`)를 다시 설치합니다. 시험 빌드는 진짜 업데이트를 받지 못합니다.

macOS 예(같은 버전들): 받은 앱의 코드 서명을 확인하므로 릴리스 인증서로 서명한 dmg를 씁니다. 서버 폴더는 `releases/latest/download/next-macos.json`, `releases/download/v<버전>/TalkNap.dmg`입니다.

```bash
export TALKNAP_TEST_FEED=http://127.0.0.1:8765/
for v in 2.7.0 2.7.1 2.7.2; do   # 버전마다 빌드해 dmg(와 2.7.0은 앱)를 따로 복사
  packaging/macos/build.sh --version $v --features test-feed --dmg \
    --sign-p12 ~/.keys/talknap-macos-signing.p12 --sign-password-file ~/.keys/talknap-macos-signing.password
done
# via.json: url은 …/releases/download/v2.7.1/TalkNap.dmg
cargo run --manifest-path tools/feed-sign/Cargo.toml --features test-feed -- next <2.7.2 dmg> 2.7.2 v2.7.2 macos <서버>/releases/latest/download/next-macos.json --via via.json --key-file tools/test-feed/test-key.pk8
```

시험 2.7.0 앱을 `/Applications`에 설치하고 켭니다. 1분 뒤 `update check: 2.7.1 available`이 남으면 알림의 [업데이트](또는 `/Applications/TalkNap.app/Contents/MacOS/TalkNap --update --quiet`)로 2.7.1, 같은 방법으로 2.7.2로 올라갑니다. 끝나면 보통 빌드를 다시 설치합니다.

## 릴리스

### 처음 한 번: 업데이트 서명 키

```powershell
cargo run --release --manifest-path tools/feed-sign/Cargo.toml -- keygen $HOME\.keys\signing-ed25519-primary.key
cargo run --release --manifest-path tools/feed-sign/Cargo.toml -- keygen $HOME\.keys\signing-ed25519-backup.key
Get-Content $HOME\.keys\signing-ed25519-primary.key -Raw | gh secret set SIGNING_KEY_ED25519
```

- Ed25519 키 두 개(주 키, 예비 키)를 저장소 밖에 만듭니다. 출력되는 공개키 두 개를 `src/keys.rs`에 넣습니다(개인키는 출력하지 않음).
- 주 키의 개인키를 `SIGNING_KEY_ED25519` 시크릿으로 저장합니다(`gh` 로그인 필요).
- 키를 바꿀 때는 새 공개키를 넣은 버전을 먼저 낸 뒤에 새 키로 서명합니다. 설치된 앱은 자기 안의 공개키만 믿습니다.
- **개인키 두 개를 반드시 백업하세요**(비밀번호 관리자, 암호화한 USB 등). GitHub 시크릿은 다시 꺼내 볼 수 없습니다.
  예비 키는 릴리스에 쓰지 않으니 백업한 뒤 PC에서 지워 두세요. 주 키를 잃어버리면 예비 키로 서명한 업데이트로 키를 바꿀 수 있습니다.
- 바뀐 `src/keys.rs`(공개키만 들어 있음)를 커밋합니다.

### 처음 한 번: macOS 코드 서명 인증서

```bash
tools/new-macos-signing-cert.sh
tools/new-macos-signing-cert.sh --set-secret
```

- 자체 서명 인증서 "TalkNap Code Signing"(무료)을 저장소 밖(`~/.keys/talknap-macos-signing.p12`, `.password`)에 만들고 SHA-1을 출력합니다. 그 값이 `src/platform/macos.rs`의 `SIGNING_CERT_SHA1`에 들어갑니다.
- `--set-secret`은 `MACOS_SIGNING_P12_TALKNAP`, `MACOS_SIGNING_PASSWORD_TALKNAP` 시크릿을 저장합니다(`gh` 로그인 필요).
- **두 파일을 반드시 백업하세요.** 인증서를 바꾸면 설치된 앱이 업데이트를 거부합니다.
- 옛 인증서 "KakaoAdHide Code Signing"은 `--name KakaoAdHide`로 만들고(시크릿 `MACOS_SIGNING_P12`, `MACOS_SIGNING_PASSWORD`), 2.7.0을 내고 확인하기 전에 2.6.x 패치를 낼 때만 필요합니다. 두 파일을 그때까지 보관합니다.

### 버전마다

버전 규칙: 버그 수정은 셋째 자리(2.0.**1**), 새 기능은 둘째 자리(2.**1**.0), 방식이 크게 바뀌면 첫째 자리(**3**.0.0).

1. 버전을 올립니다.
   - `VERSION` 파일과 `Cargo.toml`의 `version`을 새 버전으로 바꿉니다.
   - `Cargo.lock`도 맞춥니다. 빠뜨리면 CI(`--locked`)가 실패합니다.
     ```powershell
     cargo update -p talknap
     ```
2. 커밋하고 브랜치를 푸시한 뒤 PR을 열어 `main`에 합칩니다. `main`은 보호돼 있어 PR로만 바뀝니다(승인 0명). `main`에 합쳐도 릴리스는 태그를 달 때만 만들어집니다.
   ```powershell
   git switch -c chore/release-2.1.0; git add -A; git commit -m "chore: 2.1.0"; git push origin chore/release-2.1.0; gh pr create --fill
   ```
3. 합친 뒤 `main`의 그 커밋에 같은 이름의 태그를 올립니다. 태그 이름(`v2.1.0`)과 `VERSION`(`2.1.0`)이 다르면 CI가 멈춥니다.
   ```powershell
   git switch main; git pull; git tag -a v2.1.0 -m v2.1.0; git push origin v2.1.0
   ```
4. GitHub Actions가 두 플랫폼 빌드 → 업데이트 정보 서명 → 각 플랫폼 앱으로 서명 검증 → **초안(draft) 릴리스** 생성까지 합니다.
   올라가는 파일: `TalkNap.exe`, `next-windows.json`, `feed-windows.json`, `update-windows.json`, `latest-windows.json`, `TalkNap.dmg`, `next-macos.json`, `feed-macos.json`, `update-macos.json`, `latest-macos.json`, `SHA256SUMS.txt`
   - `next-*.json`(2.7.1부터 앱이 읽음)만 릴리스마다 새로 서명합니다([update-feed.md](update-feed.md)).
   - `feed-*.json`(2.6.0~2.7.0이 읽음), `update-*.json`(2.5.2가 읽음), `latest-*.json`(2.5.1 이하가 읽음)은 브릿지 파일로, `packaging/bridge/`의 파일을 해시(`SHA256SUMS`)만 확인하고 그대로 올립니다([update-feed.md](update-feed.md#브릿지-버전-252)). `feed-*.json`은 브릿지 릴리스(`next-*.json`을 읽는 첫 공개 릴리스, 계획은 2.7.1)에서만 CI가 새로 만듭니다. 옛 이름 사본(`KakaoAdHide-*.exe` 등)은 올리지 않습니다.
   - CI는 출발점마다 실제 설치된 버전의 exe·앱을 내려받아 `--verify-update`로 새 피드와 새 파일을 확인합니다(브릿지 릴리스는 v2.6.0과 v2.7.0이 `feed-*.json`으로, 그 뒤는 브릿지 버전과 `via` 경유 버전이 `next-*.json`으로). 이 확인이 실패하면 설치된 버전이 이 릴리스를 받지 못한다는 뜻이니 공개하지 않습니다.
   - 브릿지 릴리스를 공개한 뒤에는 그 릴리스의 `feed-windows.json`·`feed-macos.json`을 `packaging/bridge/`에 커밋하고 `SHA256SUMS`에 줄을 더합니다(PR, [README](../packaging/bridge/README.md)). 이 커밋 전에는 다음 릴리스를 내지 않습니다. 공개된 릴리스에 `next-*.json`이 있는데 `feed-*.json`이 커밋돼 있지 않으면 CI가 멈춥니다.
5. 초안을 확인하고, 사용자 확인을 받은 뒤 릴리스 노트를 쓰고 **Publish release**를 누르면, 그때부터 사용자에게 업데이트 알림이 갑니다.
6. 소개 페이지(`site/`)는 `main`이 바뀔 때 바로 배포되고, README는 저장소 첫 화면에 바로 보입니다. 아직 내지 않은 릴리스 파일이나 기능을 안내하는 변경(내려받기 파일 이름, 새 기능 설명 등)은 릴리스를 공개한 다음에 합칩니다.

공개 전에 태그를 다시 붙여야 하면(CI 실패를 고친 뒤 등):

```powershell
git push origin :refs/tags/v2.1.0; git tag -d v2.1.0
```

고칠 것을 PR로 `main`에 합친 뒤 3번을 다시 합니다. 공개한 태그는 옮기지 않습니다.
