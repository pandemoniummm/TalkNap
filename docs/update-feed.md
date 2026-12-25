# 업데이트 정보 파일 형식 (Windows · macOS 공통)

두 플랫폼은 같은 형식, 같은 서명 방식, 같은 공개키로 업데이트를 확인합니다. 릴리스 워크플로의 서명 단계(`tools/feed-sign`) 하나가 두 파일을 모두 만듭니다.

| 플랫폼 | 업데이트 정보 (2.7.1부터) | 받는 파일 | 확인 코드 |
|---|---|---|---|
| Windows | `next-windows.json` | `TalkNap.exe` | `src/feed.rs`, `src/updater.rs`, `src/platform/windows.rs` |
| macOS | `next-macos.json` | `TalkNap.dmg` | `src/feed.rs`, `src/updater.rs`, `src/platform/macos.rs` |

앱은 `https://github.com/pandemoniummm/TalkNap/releases/latest/download/<업데이트 정보>`를 읽습니다. 이 주소는 공개된 최신 릴리스만 가리키고, 초안은 가리키지 않습니다. 2.7.1부터 앱은 `next-*.json`만 읽습니다.

> 2.7.0 이하는 다른 파일(`feed-*.json`, `update-*.json`, `latest-*.json`)을 읽었습니다. 3.0.0부터 이 파일들을 올리지 않으므로 2.7.0 이하는 더 이상 업데이트되지 않습니다(#38). 제거하고 새로 설치하면 됩니다.

## 용어

- **경유 버전**: `next-*.json`의 `below` 규칙으로 거쳐 가게 하는 버전입니다(2.7.1 이후 앱). 목록은 `packaging/via-windows.json`·`via-macos.json`에 커밋하고 지금은 비어 있습니다(`[]`).

## JSON (`next-*.json`)

```json
{
  "platform": "windows",
  "releases": [
    { "below": "3.2.0", "version": "3.2.0", "url": "https://github.com/pandemoniummm/TalkNap/releases/download/v3.2.0/TalkNap.exe", "size": 2115584, "sha256": "<16진수 소문자>" },
    { "version": "3.5.0", "url": "https://github.com/pandemoniummm/TalkNap/releases/download/v3.5.0/TalkNap.exe", "size": 2120000, "sha256": "<16진수 소문자>" }
  ],
  "signature": "<base64>",
  "units": ["DAN-FTsOAPU4yZ6oHLGy"],
  "units_signature": "<base64>"
}
```

- `releases`는 위에서부터 읽습니다. `below`가 있는 항목은 경유 규칙이고, `below`가 없는 항목이 기본(최신)입니다. 기본 항목은 정확히 하나이고 맨 끝에 있어야 하며, 항목은 1~16개입니다.
- 버전은 숫자 2~4마디, `size`는 0보다 크고, `sha256`은 16진수 64자, 값에는 탭이나 줄바꿈이 없습니다.
- **이 모양 규칙은 바꾸지 않습니다.** 설치된 2.7.1이 검사하며, 하나라도 어긴 항목이 있으면 파일 전체를 거부합니다. 그러면 경유 규칙으로도 고칠 수 없습니다.
- `page`는 없습니다. 설치에 실패했을 때 여는 페이지는 앱이 버전으로 만듭니다(`https://github.com/pandemoniummm/TalkNap/releases/tag/v<version>`). 서명되지 않은 링크를 열지 않기 위해서입니다.
- 모르는 필드는 최상위와 항목 모두 무시합니다. 나중에 필드를 더할 여지입니다.
- UTF-8로 읽고 BOM이 있어도 받아들입니다. 64 KB를 넘으면 거부합니다.

## 서명

- 필드: `signature`
- 알고리즘: Ed25519
- 서명 대상(UTF-8): `"TalkNap-next\n" + 플랫폼`, 이어서 항목마다 한 줄씩 파일 순서 그대로
  ```
  TalkNap-next
  <platform>
  <below 또는 ->\t<version>\t<size>\t<sha256 소문자>\t<url>
  ```
  줄마다 앞에 `\n`이 붙습니다(마지막 줄 뒤에는 없음). `below`가 없으면 `-`를 씁니다.
- 앞머리 `TalkNap-next`가 옛 서명(`TalkNap\n…`)·광고 자리 서명(`TalkNap-units\n…`)과 달라서 서로 바꿔 쓸 수 없습니다. 플랫폼이 들어 있어 한쪽 목록을 다른 쪽에 쓸 수 없습니다.
- 목록 전체와 순서, 항목의 `below`·`version`·`size`·`sha256`·`url`이 모두 서명에 들어갑니다. 항목을 빼거나 순서를 바꾸면 서명이 깨집니다. 버전과 파일 해시를 함께 서명하므로 옛 릴리스 파일을 새 버전인 척 내밀어 되돌리는(다운그레이드) 것도 막습니다.
- 서명에 들어가는 값에 탭이나 줄바꿈이 있으면 읽을 때 거부합니다(모호함 방지).
- 공개키 2개(주 키, 예비 키) 중 하나만 맞으면 통과합니다. 키는 `src/keys.rs`에 있습니다(32바이트, base64).
- 개인키(PKCS#8, base64): 주 키는 GitHub Secret `SIGNING_KEY_ED25519`(CI가 서명), 예비 키는 오프라인 보관. `tools/feed-sign`이 만들고 서명합니다([development.md](development.md#처음-한-번-업데이트-서명-키)).
- `feed-sign`은 서명한 뒤 `src/keys.rs`의 키로 다시 확인하고 나서야 파일을 씁니다. 앱과 같은 `src/feed.rs`를 그대로 가져다 씁니다.

### 고르기

1. 위에서부터 `below`가 있고 지금 버전이 `below`보다 낮은 첫 항목을 고릅니다(`below`와 같은 버전은 해당 안 됨). 없으면 기본 항목입니다.
2. 고른 항목의 `version`이 지금 버전보다 **높을 때만** 업데이트가 있습니다. 아니면 최신입니다.

### 나중에 서명할 필드를 더하는 법

2.7.1의 서명 문구는 고정이라 고칠 수 없습니다. 새 필드는 새 서명 필드(예: `signature2`, 새 앞머리)로 따로 서명합니다. 2.7.1은 그 필드를 무시하고 `signature`만 봅니다. 새 필드의 뜻을 모르는 버전이 그 필드에 기대는 항목을 고르지 않도록, 새 필드를 아는 버전을 `via` 경유 버전으로 먼저 거치게 합니다. 그래서 문구에 형식 번호 줄은 넣지 않았습니다.

### 지원 정책

2.7.1부터 모든 버전이 최신까지 올라올 수 있게 이어 줍니다. 앞으로 키, 서명 방식, macOS 코드 서명 인증서를 바꾸거나 데이터를 옮길 일이 생겨도 피드 이름이나 고정 파일을 늘리지 않고 `via` 경유 버전으로 해결합니다. 경유 버전 릴리스와 v2.7.1 릴리스는 지우지 않습니다(릴리스 CI가 그 exe·앱을 내려받아 확인).

## 광고 자리 ID 목록

카카오톡이 하단 배너의 광고 자리 ID(`DAN-…`)를 바꾸면 내장 배너가 다시 보입니다. 새 버전을 내지 않고 고칠 수 있게, 업데이트 정보에 ID 목록(`units`, `units_signature`)을 따로 서명해서 싣습니다(2.5.0부터 읽음).

- 서명 대상: `"TalkNap-units\n" + 플랫폼 + "\n" + ID들을 "\n"으로 이은 것` (UTF-8). 플랫폼은 `windows` 또는 `macos`라, 한쪽 목록을 다른 쪽에 쓸 수 없습니다. 키와 알고리즘은 위 서명과 같습니다(Ed25519).
- 버전 서명과 따로 서명하므로, 목록만 바꿔도 버전 서명은 그대로입니다.
- 앱은 업데이트를 확인할 때마다 서명이 맞는 목록을 설정(`BannerUnits`)에 저장합니다. 이 목록은 앱에 들어 있는 목록(`ad-units/<플랫폼>.txt`)에 **더해서만** 씁니다. 서명이 틀리거나 ID 형식(`DAN-`와 영숫자, 20개 이하)이 아니면 무시합니다.
- Windows만 씁니다. macOS는 모든 자리에 빈 광고를 주므로 아직 쓰지 않습니다.
- `--verify-feed`는 목록이 있으면 그 서명도 확인합니다. 목록 서명은 `next-*.json`과 따로라, 릴리스 서명을 건드리지 않고 목록만 바꿀 수 있습니다.

**ID가 바뀌었을 때**

1. `server.log`에서 새 `[DAN-…]`를 확인하고 `ad-units/<플랫폼>.txt`에 추가해 main에 푸시합니다(옛 ID는 남겨 둡니다).
2. Actions → `units` → Run workflow. 최신 릴리스의 `next-*.json`에 새 목록을 서명해 다시 올립니다(`feed-sign units`).
3. 설치된 앱은 다음 업데이트 확인 때(시작 1분 뒤, 그 뒤 하루 한 번) 목록을 받습니다. 카카오톡을 다시 켜면 빈 광고가 돌아옵니다.

릴리스 때는 CI가 같은 도구로 목록을 함께 서명합니다.

## 앱이 확인하는 것

공통 (하나라도 틀리면 설치하지 않고 릴리스 페이지를 안내):

1. 형식이 맞음: `platform`이 이 앱의 플랫폼, 항목 1~16개, 기본 항목 하나가 맨 끝
2. `signature`가 공개키 중 하나로 검증됨(위 "서명 대상"). 틀리면 아무것도 고르지 않음
3. 위 "고르기"로 고른 항목의 `version`이 지금 버전보다 높음
4. `url`이 `https://github.com/pandemoniummm/TalkNap/releases/download/`(`ASSET_PREFIX`)로 시작. 주소에 `..`가 있으면 거부
5. 받은 파일의 크기와 SHA-256이 고른 항목과 같음

macOS는 여기에 더해 dmg 안의 앱을 확인합니다.

6. dmg를 읽기 전용으로 마운트하고, 볼륨 바로 아래의 `TalkNap.app`(바로가기가 아닌 실제 폴더)을 복사
7. 번들 ID `io.github.pandemoniummm.TalkNap`, 버전이 고른 항목의 `version`과 같음
8. 코드 서명이 번들 전체에서 유효하고, 릴리스 인증서(`TalkNap Code Signing`, SHA-1은 `src/platform/macos.rs`의 `SIGNING_CERT_SHA1`)로 서명됨

그다음 앱이 종료되면 별도 스크립트가 새 앱을 옆에 복사하고 바꿔 끼웁니다. 실패하면 이전 앱을 되돌려 놓고, 어느 쪽이든 다시 실행합니다.

## 릴리스 워크플로의 확인

- 이번 릴리스 패키지로 `feed-sign next`·`units`가 `next-*.json`을 만들고, 서명한 뒤 `src/keys.rs`의 키로 다시 확인합니다.
- Windows: 만든 exe가 `--verify-feed next-windows.json TalkNap.exe`로 직접 확인 (exe에 들어간 버전과 기본 항목의 버전이 같은지도 확인)
- macOS: dmg에서 꺼낸 앱이 `--verify-feed next-macos.json TalkNap.dmg`로 직접 확인 (위 1~8을 사용자와 같은 코드로 실행)
- 설치된(옛) 버전으로 새 릴리스를 확인: `--verify-update <next-*.json> <패키지>`. 그 앱 버전으로 "고르기"를 해서 나온 항목의 패키지를 받아, 항목과 맞고 항목의 버전이 그 앱 버전과 **같거나 높으면** 됩니다. 종료 코드는 0 확인됨, 3 확인 실패, 4 버전이 맞지 않거나 읽을 수 없음, 1 그 밖의 오류입니다. `--verify-feed`는 기본 항목의 버전이 이 앱 버전과 **같아야** 합니다(아니면 4).
- 출발점마다 한 칸씩 확인합니다. 칸마다 증명하면 사슬 전체가 이어집니다.
  - 2.7.1(가장 오래된 지원 버전, 워크플로의 `$oldest`)과 `via` 목록의 각 경유 버전마다, 그 버전의 실제 exe·앱이 `--verify-update next-*.json`을 합니다. 넘기는 패키지는 `feed-sign pick`이 고른 것(이번 릴리스 파일 또는 그 경유 버전 릴리스의 파일)입니다.
- 위가 하나라도 실패하면 초안을 만들지 않습니다. 초안에는 패키지와 `next-*.json`이 올라갑니다.

## macOS 코드 서명 인증서

자체 서명 인증서라 무료지만, 처음 실행할 때 "그래도 열기"가 필요합니다. 업데이트는 이 인증서로 서명된 앱만 설치합니다.

- 만들기: `tools/new-macos-signing-cert.sh` (개인키는 `~/.keys/`, 저장소 밖)
- CI 등록: `tools/new-macos-signing-cert.sh --set-secret` → `MACOS_SIGNING_P12_TALKNAP`, `MACOS_SIGNING_PASSWORD_TALKNAP`
- 인증서 이름은 `TalkNap Code Signing`(`SIGNING_CERT_SHA1`)이고, 설치된 앱은 이 인증서로 서명된 `TalkNap.app`만 받습니다.
- **인증서를 바꾸면** 설치된 앱이 새 버전을 거부합니다(수동 업데이트 필요). 나중에 Apple Developer ID로 옮길 때는, 먼저 두 서명을 모두 받아들이는 버전(`src/platform/macos.rs`의 `requirement`에 팀 ID 추가)을 내고, 그 버전을 `packaging/via-macos.json`에 올려 `below` 규칙으로 먼저 거쳐 가게(`via` 경유 버전) 한 다음에 서명을 바꿉니다. 새 피드 이름은 만들지 않습니다.
