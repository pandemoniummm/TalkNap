# 개발 문서

사용 방법은 [README](../README.md)를 보세요. 이 문서는 빌드와 릴리스를 다룹니다.

## 구조

Rust 하나로 두 플랫폼을 만듭니다.

| 경로 | 내용 |
|---|---|
| `src/` | 공통: 로컬 HTTPS 서버(`server.rs`), 빈 광고(`banner.rs`), 인증서(`certs.rs`), hosts(`hosts.rs`), 설정 단계(`setup.rs`), 업데이트(`feed.rs`, `updater.rs`), 트레이·메뉴 막대(`ui.rs`), 사용자에게 보이는 모든 문구(`text.toml`, 창과 알림은 `notices.rs`가 채움) |
| `src/platform/` | `windows.rs`(설치·레지스트리·UAC·인증서 저장소), `macos.rs`(앱 번들·키체인·LaunchAgent) |
| `packaging/` | `windows/build.ps1`(`dist/TalkNap.exe`), `macos/build.sh`(`TalkNap.app` 번들·서명·`dist/TalkNap.dmg`), `macos/Info.plist` |
| `tools/` | 업데이트 정보 만들기·서명(`feed-sign/`, Ed25519), macOS 코드 서명 인증서(`new-macos-signing-cert.sh`), 업데이트 리허설용 시험 키(`test-feed/`) |
| `packaging/via-*.json` | `next-*.json`에 넣을 경유 버전 목록(`below`·`version`·`url`·`size`·`sha256`). 처음엔 빈 목록 `[]` |
| `assets/` | 아이콘 원본: 앱 아이콘(`icon.svg`), 단색 기호(`icon-line.svg`, 사이드바 버튼과 트레이 모양) |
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
- 버튼은 카카오톡 메인 창이 앞에 있지 않으면 흐려집니다(채팅방·설정 창이 앞이어도). 웹뷰는 창 상태를 모르므로 앱이 알아내고, 빈 광고가 `/talknap/state?t=<토큰>`에 SSE 연결 하나를 열어 상태가 바뀔 때 받습니다(`server::set_kakao_active`).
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
| 버튼 모양 | 윤곽선 팻말 | 윤곽선 팻말 | 앱 아이콘(#73)의 팻말을 선으로. 크기는 카카오톡 아래쪽 사이드바 아이콘 높이에 맞춤(Windows 100 %: 카카오톡 21~23 px, 팻말 22 px, #77) |
| 다크 모드 | ➖ | ✅ | Windows 카카오톡에 다크 모드가 없음 |
| 알릴 일은 시스템 알림으로 | ✅ | ✅ | 알림을 못 띄우면(권한 거절 등) 대화상자. 제거 확인·오류는 늘 대화상자. macOS 알림 버튼은 시작할 때 등록한 묶음(`notices::BUTTON_SETS`)만 보이고, 마우스를 올리면 "옵션" 아래에 나옴 |
| 대화상자 버튼에 할 일 이름(시작·계속·나중에 등) | ✅ | ✅ | Windows는 작업 대화상자(공용 컨트롤 6, exe 매니페스트) |
| 켜져 있을 때 다시 실행하면 답하기 | ✅ | ✅ | 광고 칸을 아직 비우지 않았으면 다시 묻고, hosts가 풀렸으면 "광고 차단이 풀렸습니다"(다시 비우기), 아니면 "이미 켜져 있습니다" 알림. macOS는 Finder 등으로 다시 열면 `Event::Reopen`, 다른 위치의 사본이나 `open -n`이면 분산 알림 |
| 답하지 않는 다른 사본이 켜져 있으면 끌지 묻기 | ✅ | ✅ | Windows: 다른 위치의 exe는 설치로 처리(켜진 쪽을 끄고 바꿔 끼움)하니, 설치된 앱을 다시 실행했는데 켜진 쪽이 3초 안에 답하지 않으면(`Local\TalkNap.Answered`, 얼어 있음) "TalkNap이 응답하지 않음"과 [끄고 다시 켜기]. 켜진 쪽은 잠금을 잡을 때 데이터 폴더의 `instance`에 pid와 시작 시각을 적고, 끌 때 둘이 맞는지 봄(맞지 않으면 안내만). 실기 확인: 일시정지한 사본. macOS: 손으로 실행했는데 잠금을 다른 사본이 잡고 있고 그 사본이 3초 안에 답하지 않으면(멈춘 사본) "다른 곳에서 실행 중"과 그 앱 위치, [끄고 이 앱 켜기]. 위치를 모르면 안내만. 로그인할 때(`--run`)는 묻지 않음. macOS는 켜진 쪽이 다시 실행 신호를 받으면 데이터 폴더의 `answered`를 고쳐 쓰고, 새 사본은 3초 기다림. 실기 확인: 멈춘(SIGSTOP) 사본 (#18) |
| server.log에 시작·업데이트·설정·패닉 기록 | ✅ | ✅ | 시작(버전, OS, 로그인 실행), 업데이트 확인·받기·검증, 광고 칸 준비 결과, 패닉 메시지와 위치 |
| 트레이 / 메뉴 막대 아이콘 | ✅ | ✅ | |
| hosts가 풀리면 알림으로 다시 비우기 | ✅ | ✅ | Windows는 hosts 폴더 변경·네트워크 변경·절전 해제 때 바로, macOS는 hosts 파일 변경(kqueue)·주소 변경(라우팅 소켓)·절전 해제 때 바로, 둘 다 10분마다도 확인. 알림이나 [다시 비우기]를 누르면 관리자 권한을 묻고 다시 씀. 권한을 거절하면 "광고 칸 비우기 실패" |
| 업데이트 확인·설치 | ✅ | ✅ | |
| 경유 피드(`next-*.json`) | ⏳ | ⏳ | 2.7.1부터 앱이 `next-*.json`만 읽고 `below` 경유 규칙을 따름. Windows·macOS 모두 시험 빌드 리허설(2.7.0 → 경유 2.7.1 → 2.7.2, "업데이트 리허설") 통과, 2.7.1이 `next-*.json`을 읽는 것도 실기 확인. 3.0.0을 2.7.1에서 업데이트로 받는 것까지 실기 확인 뒤 ✅ |
| 자동 업데이트 | ✅ | ✅ | 메뉴 "자동 업데이트"(기본 켜짐, 설정 `UpdateCheck`). 켜져 있으면 1분 뒤·하루 한 번 확인에서 찾은 새 버전을 묻지 않고 설치하고, 새 버전이 "업데이트 완료"를 알림(업데이트 직후에는 아래 행처럼 미룸). 설치하지 못하면(macOS 응용 프로그램 폴더 밖 등) 아래처럼 알림으로 물음. 내려받기 실패처럼 설치를 해 보고 실패한 것은 아래 "자동 설치 실패를 알림". 끄면 메뉴의 업데이트 확인으로만. macOS는 리허설(2.7.0 → 2.7.1 → 2.7.2가 묻지 않고 바뀜, 응용 프로그램 폴더 밖은 알림만, 메뉴로 끄면 확인 안 함)로 확인(#68). Windows도 리허설(2.7.0 → 2.7.1 → 2.7.2가 묻지 않고 바뀌고 2.7.2에서 최신으로 멈춤)로 확인 (#37) |
| 이어진 업데이트의 "업데이트 완료"는 한 번만 | ✅ | ✅ | 자동 업데이트가 켜져 있으면 업데이트 직후 알림을 미루고 바로 확인. 묻지 않고 더 새 버전으로 넘어가면 그 버전에 맡기고, 마지막 버전이 처음 버전을 "이전 버전"으로 알림(설정 `UpdatedFrom`). 최신·확인 실패·설치 실패·그 자리 설치 불가·건너뛴 버전이면 바로, 꺼져 있으면 시작할 때 바로. 경유 버전에 이 코드가 있어야 함(2.7.1을 거치면 두 번 뜸). macOS도 리허설(2.7.2에서 한 번, 응용 프로그램 폴더 밖·설치 실패는 바로)로 확인. 이 두 경우 "업데이트 완료"와 뒤이은 알림("새 버전" 또는 "업데이트 실패")이 함께 떠 배너는 뒤의 것만 캡처됐고, "업데이트 완료"는 알림 센터에 남음 (#80) |
| 자동 설치 실패를 알림 | ⏳ | ✅ | 묻지 않고 설치하다 실패하면(내려받기, 파일 확인 등) "새 버전" 대신 "업데이트 실패 — 설치하지 못했습니다. 다시 할까요?" 알림(버튼은 같음). "새 버전" 알림과 따로 버전마다 한 번(설정 `FailedVersion`)이라, 먼저 "새 버전"으로 알린 버전이 실패해도 알림. 다시 눌러 실패하면 창으로 알림. macOS는 리허설(손상된 패키지)에서 알림, 알림의 [업데이트]로 다시 설치, 알림이 꺼졌을 때의 창까지 확인 (#86) |
| 새 버전을 알림 버튼으로 묻기 | ✅ | ✅ | 메뉴의 업데이트 확인이나 자동 설치를 못 했을 때. 알림이나 [업데이트]를 누르면 바로 설치 |
| 설치·업데이트 후 TalkNap 다시 실행 | ✅ | ✅ | |
| 2.7.0 이하에서 업데이트 | ➖ | ➖ | 3.0.0부터 지원하지 않음(#38). 2.7.0 이하가 읽던 업데이트 정보(`feed-*.json` 등)를 더 올리지 않고, 옛 설치를 옮기는 코드도 없음. 제거하고 새로 설치 |
| 업데이트 중 앱 자리가 비지 않게 | ➖ | ✅ | macOS: 바꿔 끼우기 스크립트가 새 앱의 `--swap-app`(APFS `renamex_np` `RENAME_SWAP`)으로 한 번에 맞바꿈. 맞바꾸지 못하면(APFS 아님 등) 예전처럼 옮겨 두고 바꿈. 옛 버전이 받은 새 앱의 `--swap-app`을 부르므로 이 옵션은 없애지 않음. 이 스크립트를 가진 버전이 다음 업데이트를 받을 때부터 적용. 시작할 때 앱 옆의 `.TalkNap.app.update-<pid>`·`.TalkNap.app.previous-<pid>`를 그 pid의 스크립트가 끝났으면 지움(응용 프로그램 폴더의 앱만). Windows는 앱 옆에 사본을 두지 않음(받은 파일은 `%TEMP%`, 시작할 때 `cleanup_update_temp`가 지움) (#19) |
| 로그인할 때 실행 | ✅ | ✅ | Windows: 시작 프로그램 바로가기(설치의 일부). 제거하면 작업 관리자의 켜기/끄기 기록도 지움. macOS: LaunchAgent가 `open -a` 대신 앱 실행 파일을 직접 실행해 "백그라운드에서 허용"·알림에 `open`이 아니라 TalkNap으로 보임(아이콘은 팀 ID가 없어 실행 파일 모양). 앱이 launchd 작업 자체가 되므로 `AbandonProcessGroup`으로 업데이트 바꿔 끼우기 스크립트가 함께 죽지 않게 함. 시작할 때 LaunchAgent가 지금 앱을 가리키지 않으면(앱을 옮김) 다시 씀(응용 프로그램 폴더의 앱만) |
| 로그인 항목의 백그라운드 활동 알림 안내 | ➖ | ✅ | macOS가 로그인 항목을 보고 띄우는 "백그라운드 활동" 알림은 문구를 바꿀 수 없어, 처음 설치할 때 첫 실행 창(로그인 항목을 넣었을 때만)과 메뉴에서 "로그인할 때 실행"을 켤 때 알림으로 무슨 항목인지 알림. 첫 실행 창은 맥 전용 본문(긴 문장으로 넓은 창, 주소는 한 줄에 하나). 끄고 다시 켜면 macOS는 알림을 다시 띄우지 않음(실기 확인) (#32) |
| 응용 프로그램 폴더로 옮기기 창에 지금 위치 | ➖ | ✅ | "지금 디스크 이미지(TalkNap 2.7.1)에서 실행 중입니다." 디스크 이미지(`hdiutil info`)·외장 디스크·다운로드·데스크탑·문서 폴더, 그 밖은 경로. App Translocation으로 옮겨져 실행되면 원래 위치를 물어봄(`SecTranslocateCreateOriginalPathForURL`, 격리 표시를 붙인 dmg로 실기 확인) (#32) |
| 직접 실행할 때 카카오톡 켜기(꺼져 있으면, 새 빈 광고 받기) | ✅ | ✅ | 로그인할 때는 카카오톡 자체 설정을 따름. 이미 켜져 있으면 다시 켜지 않음 |
| 메뉴에서 카카오톡 다시 시작(새 빈 광고 받기) | ✅ | ✅ | Windows는 카카오톡 프로세스를 끝내고 다시 켬(창을 닫으면 트레이로 숨기만 함). macOS는 꺼진 직후 `open`이 -600으로 실패할 수 있어 켜질 때까지 다시 시도 |
| 설정이 끝났을 때 카카오톡이 켜져 있으면 다시 시작할지 묻기 | ⏳ | ✅ | 첫 설치·"광고 칸 비우기 다시 하기"·인증서 갱신 뒤 서버가 돌고 카카오톡이 켜져 있으면 묻고, [다시 시작]이면 메뉴의 "카카오톡 다시 시작"과 같게 함. 묻지 않고 끄지는 않음(통화·쓰던 메시지가 끊길 수 있음). 카카오톡이 꺼져 있으면 묻지 않고 직접 실행할 때처럼 켬. macOS는 실기로 확인, Windows는 확인 뒤 ✅ (#22) |

## 아이콘

`assets/icon.svg`를 고친 뒤 아이콘 파일을 다시 만듭니다(결과물은 커밋합니다. 앱 빌드에는 이 도구가 필요 없습니다).

```bash
cargo run --release --manifest-path tools/icon-gen/Cargo.toml
```

소개 페이지(`site/`)는 `icon.svg`와 `icon-256.png` 사본을 씁니다. 아이콘을 바꾸면 `site/`에도 복사합니다.

사이드바 버튼(`banner.rs`)과 트레이 아이콘(`ui.rs`의 `icon_rgba`)은 `assets/icon-line.svg`와 같은 모양을 코드로 그립니다. 모양을 바꾸면 셋을 함께 고칩니다.

README의 카카오톡 창 그림(`assets/readme/kakaotalk*.svg`)은 `python3 tools/site/window.py`로 만듭니다. 메뉴 버튼 모양을 바꾸면 이 스크립트의 `BUTTON`도 고치고 다시 실행합니다. 링크 미리보기(`site/og.png`)는 이 그림을 써서 `swift tools/site/og.swift`(macOS, 저장소 폴더에서)로 만들므로 이어서 실행합니다.

README 맨 위 배너(`assets/readme/banner-*.svg`)는 `swift tools/site/banner.swift`(macOS, 저장소 폴더에서)로 만듭니다. GitHub는 SVG에 웹 글꼴을 쓰지 못하므로 글자를 윤곽선으로 넣습니다. 문구를 바꾸려면 SVG가 아니라 이 스크립트를 고칩니다.

macOS는 번들 ID로 찾은 앱 아이콘을 시스템 아이콘 캐시에 두고 갱신하지 않아, 아이콘을 바꾼 뒤 업데이트한 앱은 알림에 옛 아이콘이 남습니다(재부팅해도 그대로, #79). 앱이 고치지 않고 릴리스 노트와 README "자주 묻는 질문"에 아래 두 줄을 안내합니다(첫 줄은 캐시를 지우고, 둘째 줄은 알림 프로세스를 다시 시작합니다. 지운 캐시는 macOS가 다시 만듭니다).

```bash
sudo rm -rf /Library/Caches/com.apple.iconservices.store
killall NotificationCenter usernotificationsd
```

## 빌드

```bash
cargo test                       # 공통 테스트
packaging/macos/build.sh --dmg   # macOS: target/TalkNap.app, dist/TalkNap.dmg
```

```powershell
powershell -ExecutionPolicy Bypass -File packaging\windows\build.ps1   # Windows: dist\TalkNap.exe
```

질문·오류 창을 모두 차례로 띄워 문구와 버튼을 볼 때는 `cargo run --example dialogs`(제목에 든 말로 고르기: `-- 업데이트`)를 씁니다. 앱과 같은 코드로 창만 띄우고, 설치나 설정은 하지 않습니다. `-- --shots <폴더>`는 창마다 따로 띄워 캡처하고 닫습니다(Windows는 창만, macOS는 화면 전체). PR에서는 `build` 워크플로의 두 빌드 작업이 빌드 뒤에 캡처해 Actions 결과 파일(`dialogs-Windows`, `dialogs-macOS`)로 올립니다. 캡처가 실패해도 빌드 작업은 실패하지 않습니다.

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
2. 1분 뒤 확인에서 묻지 않고 2.7.1로 바뀌고, 2.7.1은 "업데이트 완료"를 미루고 바로 확인해 2.7.2로 바뀝니다. 알림은 2.7.2에서 한 번(이전 버전 2.7.0). 자동 업데이트를 끄면 메뉴의 업데이트 확인 → 알림 → [업데이트]로 같은 길을 봅니다.
3. `server.log`의 `update check: … available`, `installing automatically`, `update notice held`/`shown`, `started`로 확인합니다.
4. 끝나면 보통 빌드(`target\release\TalkNap.exe`)를 다시 설치합니다. 시험 빌드는 진짜 업데이트를 받지 못합니다.

macOS 예(같은 버전들): 받은 앱의 코드 서명을 확인하므로 앱을 릴리스 인증서로 서명한 dmg를 씁니다(dmg 자체는 서명하지 않음). 서버 폴더는 `releases/latest/download/next-macos.json`, `releases/download/v<버전>/TalkNap.dmg`입니다.

```bash
export TALKNAP_TEST_FEED=http://127.0.0.1:8765/
for v in 2.7.0 2.7.1 2.7.2; do   # 버전마다 빌드해 dmg(와 2.7.0은 앱)를 따로 복사
  packaging/macos/build.sh --version $v --features test-feed --dmg \
    --sign-p12 ~/.keys/talknap-macos-signing.p12 --sign-password-file ~/.keys/talknap-macos-signing.password
done
# via.json: url은 …/releases/download/v2.7.1/TalkNap.dmg
cargo run --manifest-path tools/feed-sign/Cargo.toml --features test-feed -- next <2.7.2 dmg> 2.7.2 v2.7.2 macos <서버>/releases/latest/download/next-macos.json --via via.json --key-file tools/test-feed/test-key.pk8
```

시험 2.7.0 앱을 `/Applications`에 설치하고 켭니다. 1분 뒤 확인에서 묻지 않고 2.7.1, 이어서 2.7.2로 바뀌고 "업데이트 완료"는 2.7.2에서 한 번 뜹니다(이전 버전 2.7.0). 자동 업데이트를 끄면 메뉴의 업데이트 확인 → 알림 → [업데이트]로 같은 길을 봅니다. 끝나면 보통 빌드를 다시 설치합니다.

## 실기 확인

실제 카카오톡에서 봅니다. 데이터 폴더의 `server.log`(64 KB에서 `server.log.old`로 넘김)에 TLS 성공/실패, 요청 경로, 광고 자리 `[DAN-…]`가 남습니다. 카카오톡이 새 빈 광고를 받게 하려면 카카오톡을 다시 켭니다(앱만 다시 켜면 이전 광고 페이지가 남음).

### macOS

- 데이터 폴더: `~/Library/Application Support/TalkNap`. 설정은 `settings.json`.
- 릴리스 인증서로 빌드하고 설치:
  ```bash
  packaging/macos/build.sh --sign-p12 ~/.keys/talknap-macos-signing.p12 --sign-password-file ~/.keys/talknap-macos-signing.password
  pkill -f '/Applications/TalkNap.app/Contents/MacOS/'; rm -rf /Applications/TalkNap.app
  ditto target/TalkNap.app /Applications/TalkNap.app && open /Applications/TalkNap.app
  ```
- 창(질문·안내·오류)은 `CFUserNotification`으로 띄워 앱이 아니라 UserNotificationCenter의 창입니다. 앱이 먼저 꺼지면 창만 남을 수 있습니다(`killall UserNotificationCenter`). 앱 아이콘은 실행 파일에 넣어 둔 것을 창이 떠 있는 동안만 임시 파일로 씁니다(제거한 뒤의 창에는 번들이 없음).
- Intel Mac은 CI(`test-macos-intel`)로만 테스트합니다.
- 처음 받는 사람처럼 설치해 보기: dmg를 브라우저나 AirDrop으로 받아(격리 표시가 붙음) 엽니다. dmg는 바로 열리고 "그래도 열기"는 앱을 처음 켤 때 한 번만 필요해야 합니다. dmg는 일부러 서명하지 않습니다. 자체 서명한 dmg는 macOS가 따로 한 번 더 막습니다(#98).

### Windows

- 데이터 폴더: `%LOCALAPPDATA%\TalkNap`.
- `cargo build --release` 뒤 `target\release\TalkNap.exe`를 실행하면 설치됩니다(실행 중인 것을 멈추고 바꿔 끼움). 카카오톡은 트레이 → 종료로 완전히 끈 뒤 다시 켭니다.
- 창을 재거나 캡처하는 도구는 모니터별 DPI 인식(`SetProcessDpiAwarenessContext -4`)을 켭니다. 배율이 다른 모니터에서는 값이 틀어집니다.
- Defender가 서명 없는 로컬 빌드를 `Trojan:Win32/Bearfoos.A!ml`(ML)로 잡을 수 있습니다. 넘기기 전에 검사합니다.
  ```powershell
  & "$env:ProgramFiles\Windows Defender\MpCmdRun.exe" -Scan -ScanType 3 -File <exe> -DisableRemediation
  ```
- Windows PowerShell 5.1: `Set-Content -Encoding utf8`은 BOM을 붙입니다(`[IO.File]::WriteAllText`와 `UTF8Encoding($false)` 사용). `Copy-Item`은 옛 수정 시각을 유지해 cargo가 다시 빌드하지 않을 수 있습니다(파일을 touch).

## Claude Code 설정

`.claude/settings.json`과 `.claude/hooks/`는 CLAUDE.md의 규칙 가운데 기계가 막을 수 있는 것을 막습니다. 두 플랫폼이 같이 쓰고, 훅은 `sh`로 돕니다(Windows는 Git Bash 필요). 훅 자체가 오류나 시간 초과로 끝나면 막지 않고 넘어갑니다.

- `~/.keys/` 읽기 차단: 파일 도구와 `cat` 같은 명령만 막는 안전장치이고, 모든 프로그램을 막지는 못합니다. `build.sh --sign-p12 …`는 그대로 됩니다.
- `no-direct-run.sh`: Windows에서 `TalkNap.exe` 직접 실행과 `cargo run`을 막습니다. `explorer.exe`로 띄우기, Defender 검사, 복사는 됩니다.
- `pre-push-check.sh`: `git push` 전에 clippy와 테스트를 돌리고 실패하면 막습니다. `main`과 다른 파일이 CI도 건너뛰는 것(`site/`, `docs/`, `*.md`)뿐이면 건너뜁니다. `build.yml`의 `paths-ignore`를 바꾸면 여기도 바꿉니다.
- 혼자만 쓸 설정은 `.claude/settings.local.json`에 둡니다(커밋되지 않음).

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
   올라가는 파일: `TalkNap.exe`, `next-windows.json`, `TalkNap.dmg`, `next-macos.json`, `SHA256SUMS.txt`
   - `next-*.json`(2.7.1부터 앱이 읽음)을 릴리스마다 새로 서명합니다([update-feed.md](update-feed.md)).
   - CI는 출발점마다 실제 설치된 버전의 exe·앱을 내려받아 `--verify-update`로 새 피드와 새 파일을 확인합니다(2.7.1과 `via` 경유 버전). 이 확인이 실패하면 설치된 버전이 이 릴리스를 받지 못한다는 뜻이니 공개하지 않습니다.
5. 초안을 확인하고(macOS는 초안의 dmg를 브라우저로 받아 "처음 받는 사람처럼 설치해 보기"까지), 사용자 확인을 받은 뒤 릴리스 노트를 쓰고 **Publish release**를 누르면, 그때부터 사용자에게 업데이트 알림이 갑니다.
6. 소개 페이지(`site/`)는 `main`이 바뀔 때 바로 배포되고, README는 저장소 첫 화면에 바로 보입니다. 아직 내지 않은 릴리스 파일이나 기능을 안내하는 변경(내려받기 파일 이름, 새 기능 설명 등)은 릴리스를 공개한 다음에 합칩니다.

공개 전에 태그를 다시 붙여야 하면(CI 실패를 고친 뒤 등):

```powershell
git push origin :refs/tags/v2.1.0; git tag -d v2.1.0
```

고칠 것을 PR로 `main`에 합친 뒤 3번을 다시 합니다. 공개한 태그는 옮기지 않습니다.

이미 낸 버전에 급한 패치가 필요한데 `main`에 아직 내지 않을 변경이 있으면, 그 버전 태그에서 `release/<버전>.x` 브랜치를 따서 고치고 거기에 태그를 답니다.
