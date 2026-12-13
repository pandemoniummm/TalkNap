# 업데이트 정보 파일 형식 (Windows · macOS 공통)

두 플랫폼은 같은 형식, 같은 서명 방식, 같은 공개키로 업데이트를 확인합니다. 릴리스 워크플로의 서명 단계(`tools/feed-sign`) 하나가 두 파일을 모두 만듭니다.

| 플랫폼 | 업데이트 정보 (2.7.1부터) | 받는 파일 | 확인 코드 |
|---|---|---|---|
| Windows | `next-windows.json` | `TalkNap.exe` | `src/feed.rs`, `src/updater.rs`, `src/platform/windows.rs` |
| macOS | `next-macos.json` | `TalkNap.dmg` | `src/feed.rs`, `src/updater.rs`, `src/platform/macos.rs` |

앱은 `https://github.com/pandemoniummm/TalkNap/releases/latest/download/<업데이트 정보>`를 읽습니다. 이 주소는 공개된 최신 릴리스만 가리키고, 초안은 가리키지 않습니다. 2.7.1부터 앱은 `next-*.json`만 읽습니다.

> 옛 버전 호환: 2.6.0·2.7.0은 `feed-*.json`을, 2.5.2는 `update-*.json`을, 2.5.1 이하는 `latest-*.json`을 읽습니다. 이 파일들은 각각 브릿지 버전의 것으로 고정해 두고 릴리스마다 **바이트 그대로** 다시 올립니다(`packaging/bridge/`, [README](../packaging/bridge/README.md)). 그래서 옛 버전도 브릿지 버전을 거쳐 최신 버전까지 올라옵니다([2.5.2](#브릿지-버전-252), [2.6.0](#브릿지-버전-260), [2.7.1](#브릿지-버전-271)).

## 용어

- **브릿지 버전**: 옛 앱이 읽는 업데이트 정보 파일을 그 버전에 고정해, 옛 앱이 억지로 거쳐 가게 하는 버전입니다. 옛 앱은 경유 규칙을 모릅니다. 2.5.2, 2.6.0, 2.7.1.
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

1.0.0부터 모든 버전이 최신까지 올라올 수 있게 이어 줍니다. 앞으로 키, 서명 방식, macOS 코드 서명 인증서를 바꾸거나 데이터를 다시 옮길 일이 생겨도 피드 이름이나 고정 파일을 늘리지 않고 `via` 경유 버전으로 해결합니다.

## 옛 형식 (`feed-*.json`, 2.6.0 ~ 2.7.0이 읽음)

2.7.1부터 앱은 읽지 않고, 브릿지 파일로만 남아 있습니다. 서명 대상은 `"TalkNap\n" + version + "\n" + sha256`이고, 필드는 아래와 같습니다. 이 형식의 파일은 2.7.1 릴리스가 마지막으로 만들었습니다.

```json
{
  "version":   "1.1.0",
  "url":       "https://github.com/pandemoniummm/TalkNap/releases/download/v1.1.0/TalkNap.dmg",
  "size":      1234567,
  "sha256":    "<받는 파일의 SHA-256, 16진수 소문자>",
  "signature_ed25519": "<base64>",
  "page":      "https://github.com/pandemoniummm/TalkNap/releases/tag/v1.1.0",
  "units":     ["DAN-FTsOAPU4yZ6oHLGy"],
  "units_signature": "<base64>"
}
```

### 브릿지 버전 (2.5.2)

서명 방식이나 업데이트 정보 이름을 바꿀 때, 옛 버전이 끊기지 않게 한 버전을 거쳐 가게 합니다.

- 1.0.0 ~ 2.5.0은 `latest-*.json`의 `signature`(RSA-3072, PKCS#1 v1.5, SHA-256, 서명 대상은 위와 같음)만 확인하고, 모르는 필드는 무시합니다. 2.5.1은 같은 파일의 `signature_ed25519`를 확인합니다.
- **2.5.2 릴리스**만 `latest-*.json`을 RSA와 Ed25519로 함께 서명해 만들었습니다. 그 두 파일이 `packaging/bridge/`에 그대로 들어 있고, 그 뒤 릴리스는 CI가 이 파일을 **바꾸지 않고** 다시 올립니다. 2.5.2의 exe·dmg는 바뀌지 않으니 다시 서명할 필요가 없습니다. 이 파일은 고치지 않습니다(서명이 깨짐).
- 그래서 2.5.1 이하는 먼저 2.5.2로 올라오고, 2.5.2는 `update-*.json`을 따라 2.6.0(아래)으로 갑니다.
- 2.5.2 다음부터 RSA 서명 코드와 키는 없습니다. RSA는 이제 `packaging/bridge/`의 서명된 파일 두 개에만 남아 있습니다.
- 2.7.1부터는 이렇게 새 파일 이름을 늘리지 않고 `via` 경유 버전으로 해결합니다([2.7.1](#브릿지-버전-271)).

### 브릿지 버전 (2.6.0)

2.6.0부터 앱은 `feed-*.json`을 `TalkNap` 서명 문구로 확인합니다. 2.5.2는 옛 문구(`KakaoAdHide\n…`)로 `update-*.json`을 확인하므로, 같은 방법으로 한 버전을 거쳐 갑니다.

- **2.6.0 릴리스**가 `update-*.json`을 옛 문구(`KakaoAdHide`)로 서명해 만들고, 이 파일이 2.6.0을 가리킵니다. 그 두 파일은 `packaging/bridge/`에 고정하고, 그 뒤 릴리스는 CI가 **바꾸지 않고** 다시 올립니다. 2.6.0의 exe·dmg는 바뀌지 않으니 다시 서명할 필요가 없습니다.
- 그래서 2.5.2는 `update-*.json`으로 2.6.0에 올라오고, 2.6.0부터는 `feed-*.json`을 따라 최신 버전으로 갑니다.
- 옛 문구는 앱 코드에도 `tools/feed-sign`에도 없습니다. 고정된 `update-*.json` 안의 서명으로만 남아 있습니다.

### 2.7.0: 이름을 TalkNap으로

2.7.0은 저장소 이름과 릴리스 파일 이름을 바꿨지만, 서명·피드 이름은 그대로라 새 브릿지 파일이 필요 없습니다.

- 2.6.0은 옛 주소(`.../KakaoAdHide/releases/latest/download/feed-*.json`)를 읽고, GitHub가 새 저장소 `TalkNap`으로 넘겨 줍니다. 그래서 **`KakaoAdHide`라는 저장소를 다시 만들지 않습니다.**
- 새 피드의 `url`은 `.../TalkNap/releases/download/…/TalkNap.exe`(또는 `TalkNap.dmg`)입니다. 2.6.0은 새 주소 접두사와 `TalkNap.app`(새 번들 ID, "TalkNap Code Signing")을 이미 받아 줍니다.
- 릴리스 CI가 공개 전에 실제 v2.6.0 exe·앱의 `--verify-update`로 새 피드와 새 파일을 확인합니다.
- `update-*.json`, `latest-*.json`은 그대로 다시 올립니다. 이 파일이 가리키는 v2.5.2·v2.6.0 릴리스의 옛 이름 파일(`KakaoAdHide-windows.exe` 등)도 그대로 둡니다.

### 브릿지 버전 (2.7.1)

2.6.0·2.7.0은 `feed-*.json`만 읽습니다. 2.7.1은 `next-*.json`을 읽는 첫 공개 릴리스이고, 마지막 브릿지 버전입니다(2.7.1 초안을 버리면 2.7.2가 브릿지 버전이 됩니다). 2.8.0에서 옛 이름(KakaoAdHide) 옮기기 코드를 지우려면 옛 설치가 모두 옮기기 코드가 있는 2.7.1을 거쳐 가야 하기 때문입니다.

- 브릿지 릴리스의 CI가 `feed-*.json`을 `TalkNap\n…` 문구로 만들어(`feed-sign bridge`) 2.7.1을 가리키게 합니다. 이 릴리스에서만 만들고, 만들기 전에 공개된 릴리스에 이미 `next-*.json`이 있으면 멈춥니다(브릿지 릴리스가 두 번 생기지 않게).
- 공개한 뒤 `feed-*.json` 두 개를 `packaging/bridge/`에 커밋하고 `SHA256SUMS`에 줄을 더합니다. 그 뒤 릴리스는 이 파일을 바꾸지 않고 해시만 확인한 뒤 올립니다.
- 브릿지 파일 셋(`latest-*`, `update-*`, `feed-*`)은 다시 서명하지 않습니다. 광고 자리 목록(`units`)도 `next-*.json`에만 다시 서명합니다.
- 비상구: 2.7.1의 `next` 읽기나 옮기기에 버그가 있으면 고친 버전을 가리키게 `feed-*.json`을 다시 서명해 고정본을 바꿀 수 있습니다. 절차는 [packaging/bridge/README.md](../packaging/bridge/README.md)에 있습니다.

## 광고 자리 ID 목록

카카오톡이 하단 배너의 광고 자리 ID(`DAN-…`)를 바꾸면 내장 배너가 다시 보입니다. 새 버전을 내지 않고 고칠 수 있게, 업데이트 정보에 ID 목록(`units`, `units_signature`)을 따로 서명해서 싣습니다(2.5.0부터 읽음).

- 서명 대상: `"TalkNap-units\n" + 플랫폼 + "\n" + ID들을 "\n"으로 이은 것` (UTF-8). 플랫폼은 `windows` 또는 `macos`라, 한쪽 목록을 다른 쪽에 쓸 수 없습니다. 키와 알고리즘은 위 서명과 같습니다(Ed25519). 2.5.0은 이 서명을 RSA로 확인하므로 목록을 무시하고, 앱에 들어 있는 목록만 씁니다. 고정된 브릿지 파일의 목록은 더 이상 다시 서명하지 않습니다.
- 버전 서명과 따로 서명하므로, 목록만 바꿔도 버전 서명은 그대로입니다. 2.5.0 이전 버전은 이 필드를 무시합니다.
- 앱은 업데이트를 확인할 때마다 서명이 맞는 목록을 설정(`BannerUnits`)에 저장합니다. 이 목록은 앱에 들어 있는 목록(`ad-units/<플랫폼>.txt`)에 **더해서만** 씁니다. 서명이 틀리거나 ID 형식(`DAN-`와 영숫자, 20개 이하)이 아니면 무시합니다.
- Windows만 씁니다. macOS는 모든 자리에 빈 광고를 주므로 아직 쓰지 않습니다.
- `--verify-feed`는 목록이 있으면 그 서명도 확인합니다. 목록 서명은 `next-*.json`과 따로라, 릴리스 서명을 건드리지 않고 목록만 바꿀 수 있습니다.

**ID가 바뀌었을 때**

1. `server.log`에서 새 `[DAN-…]`를 확인하고 `ad-units/<플랫폼>.txt`에 추가해 main에 푸시합니다(옛 ID는 남겨 둡니다).
2. Actions → `units` → Run workflow. 최신 릴리스의 `next-*.json`에 새 목록을 서명해 다시 올립니다(`feed-sign units`). 브릿지 파일(`feed-*`, `update-*`, `latest-*`)은 건드리지 않습니다.
3. 설치된 앱은 다음 업데이트 확인 때(시작 1분 뒤, 그 뒤 하루 한 번) 목록을 받습니다. 카카오톡을 다시 켜면 빈 광고가 돌아옵니다.

릴리스 때는 CI가 같은 도구로 목록을 함께 서명합니다.

## 앱이 확인하는 것

공통 (하나라도 틀리면 설치하지 않고 릴리스 페이지를 안내):

1. 형식이 맞음: `platform`이 이 앱의 플랫폼, 항목 1~16개, 기본 항목 하나가 맨 끝
2. `signature`가 공개키 중 하나로 검증됨(위 "서명 대상"). 틀리면 아무것도 고르지 않음
3. 위 "고르기"로 고른 항목의 `version`이 지금 버전보다 높음
4. `url`이 `https://github.com/pandemoniummm/TalkNap/releases/download/`(`ASSET_PREFIX`)로 시작. 옛 주소 `.../KakaoAdHide/releases/download/`(`OLD_ASSET_PREFIX`)도 허용(`ASSET_PREFIXES`. 2.6.0은 이 둘을 허용함). 주소에 `..`가 있으면 거부
5. 받은 파일의 크기와 SHA-256이 고른 항목과 같음

macOS는 여기에 더해 dmg 안의 앱을 확인합니다.

6. dmg를 읽기 전용으로 마운트하고, 볼륨 바로 아래의 `TalkNap.app`(바로가기가 아닌 실제 폴더)을 복사. (2.6.0은 `TalkNap.app`이 있으면 그것을, 없으면 `KakaoAdHide.app`을 복사)
7. 번들 ID `io.github.pandemoniummm.TalkNap`, 버전이 고른 항목의 `version`과 같음. 2.7.0은 이 짝만 받음
8. 코드 서명이 번들 전체에서 유효하고, 릴리스 인증서(`TalkNap Code Signing`, SHA-1은 `src/platform/macos.rs`의 `SIGNING_CERT_SHA1`)로 서명됨

그다음 앱이 종료되면 별도 스크립트가 새 앱을 옆에 복사하고 바꿔 끼웁니다. 실패하면 이전 앱을 되돌려 놓고, 어느 쪽이든 다시 실행합니다. 2.6.0에서 올라올 때는 같은 폴더에 `TalkNap.app`으로 넣고 `KakaoAdHide.app`을 지웁니다. 실패하면 `KakaoAdHide.app`을 그대로 둡니다.

## 릴리스 워크플로의 확인

- 고정된 브릿지 파일(`packaging/bridge/*.json`의 `latest-*`, `update-*`, 커밋된 뒤의 `feed-*`)은 복사하기 전에 `packaging/bridge/SHA256SUMS`의 해시와 같은지만 확인합니다. 바이트가 하나라도 다르면 멈춥니다.
- 이번 릴리스 패키지로 `feed-sign next`·`units`가 `next-*.json`을 만들고, 서명한 뒤 `src/keys.rs`의 키로 다시 확인합니다.
- Windows: 만든 exe가 `--verify-feed next-windows.json TalkNap.exe`로 직접 확인 (exe에 들어간 버전과 기본 항목의 버전이 같은지도 확인)
- macOS: dmg에서 꺼낸 앱이 `--verify-feed next-macos.json TalkNap.dmg`로 직접 확인 (위 1~8을 사용자와 같은 코드로 실행)
- 설치된(옛) 버전으로 새 릴리스를 확인: `--verify-update <next-*.json> <패키지>`. 그 앱 버전으로 "고르기"를 해서 나온 항목의 패키지를 받아, 항목과 맞고 항목의 버전이 그 앱 버전과 **같거나 높으면** 됩니다. 종료 코드는 0 확인됨, 3 확인 실패, 4 버전이 맞지 않거나 읽을 수 없음, 1 그 밖의 오류입니다. `--verify-feed`는 기본 항목의 버전이 이 앱 버전과 **같아야** 합니다(아니면 4).
- 출발점마다 한 칸씩 확인합니다. 칸마다 증명하면 사슬 전체가 이어집니다.
  - 브릿지 릴리스: 실제 v2.6.0과 v2.7.0의 exe·앱(옛 이름 `KakaoAdHide-windows.exe`·`KakaoAdHide-macos.dmg` 안 `KakaoAdHide.app`, 새 이름 `TalkNap.exe`·`TalkNap.dmg`)이 `--verify-update feed-*.json`으로 이번 패키지를 받아들이는지 봅니다. 설치된 2.6.0·2.7.0이 이 릴리스를 받는다는 증거입니다.
  - 그 뒤 릴리스: 고정된 `feed-*.json`의 버전(브릿지 버전)과 `via` 목록의 각 경유 버전마다, 그 버전의 실제 exe·앱이 `--verify-update next-*.json`을 합니다. 넘기는 패키지는 `feed-sign pick`이 고른 것(이번 릴리스 파일 또는 그 경유 버전 릴리스의 파일)입니다. 경유 버전이 없으면 브릿지 버전 한 칸뿐입니다.
- 위가 하나라도 실패하면 초안을 만들지 않습니다. 초안에는 `next-*.json`과 브릿지 파일이 함께 올라갑니다.

## macOS 코드 서명 인증서

자체 서명 인증서라 무료지만, 처음 실행할 때 "그래도 열기"가 필요합니다. 업데이트는 이 인증서로 서명된 앱만 설치합니다.

- 만들기: `tools/new-macos-signing-cert.sh` (개인키는 `~/.keys/`, 저장소 밖)
- CI 등록: `tools/new-macos-signing-cert.sh --set-secret` → `MACOS_SIGNING_P12_TALKNAP`, `MACOS_SIGNING_PASSWORD_TALKNAP`
- 인증서 이름은 `TalkNap Code Signing`(`SIGNING_CERT_SHA1`)이고, 2.7.0은 이 인증서로 서명된 `TalkNap.app`만 받습니다.
- 옛 인증서 `KakaoAdHide Code Signing`(`tools/new-macos-signing-cert.sh --name KakaoAdHide`, 시크릿 `MACOS_SIGNING_P12`·`MACOS_SIGNING_PASSWORD`)은 2.7.0을 내고 확인하기 전까지 2.6.x 패치를 서명할 때만 씁니다.
- **인증서를 바꾸면** 설치된 앱이 새 버전을 거부합니다(수동 업데이트 필요). 나중에 Apple Developer ID로 옮길 때는, 먼저 두 서명을 모두 받아들이는 버전(`src/platform/macos.rs`의 `requirement`에 팀 ID 추가)을 내고, 그 버전을 `packaging/via-macos.json`에 올려 `below` 규칙으로 먼저 거쳐 가게(`via` 경유 버전) 한 다음에 서명을 바꿉니다. 새 피드 이름이나 브릿지 파일은 만들지 않습니다.
