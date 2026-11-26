# 브릿지 버전 업데이트 정보

옛 버전이 읽는 업데이트 정보를 브릿지 버전의 것으로 고정해 둔 곳입니다. 릴리스 CI(`.github/workflows/build.yml`)는 이 파일들을 **바이트 그대로** 모든 릴리스에 다시 올립니다. 2.7.1부터 앱은 `next-*.json`만 읽고, 이 파일들은 옛 버전이 브릿지 버전까지 올라오는 데만 씁니다.

| 파일 | 읽는 버전 | 가리키는 브릿지 버전 |
|---|---|---|
| `latest-windows.json`, `latest-macos.json` | 2.5.1 이하 | 2.5.2 |
| `update-windows.json`, `update-macos.json` | 2.5.2 | 2.6.0 |
| `feed-windows.json`, `feed-macos.json` | 2.6.0 ~ 2.7.0 | 2.7.1 (공개 뒤 커밋) |

## 해시 파일 `SHA256SUMS`

여기 있는 `*.json`마다 `<sha256 소문자>  <파일 이름>` 한 줄씩, LF 줄바꿈입니다. CI는 복사하기 전에 모든 줄을 확인하고, 해시가 다르거나 줄이 없는 `*.json`이 있으면 멈춥니다. `feed-sign`은 옛 형식을 읽지 않으므로 고정본은 해시로만 확인합니다. git이 줄바꿈을 바꾸지 않게 `.gitattributes`에서 이 파일들을 `-text`로 둡니다.

- **고치지 마세요.** 한 글자라도 바뀌면 서명이 깨져서 옛 버전이 업데이트를 받지 못합니다.
- 해시는 커밋된 바이트로 확인합니다: `git show HEAD:packaging/bridge/<파일> | sha256sum`

## 2.5.2

2.5.1 이하는 `latest-windows.json`·`latest-macos.json`을 읽습니다. v2.5.2 릴리스에 올라간 파일 그대로이고, 옛 버전은 이 파일로 2.5.2까지 올라온 뒤 `update-*.json`을 따라갑니다.

- 1.0.0 ~ 2.5.0은 RSA `signature`, 2.5.1은 `signature_ed25519`로 확인합니다.
- 자세한 내용: [docs/update-feed.md](../../docs/update-feed.md#브릿지-버전-252)

## 2.6.0

2.5.2는 `update-windows.json`·`update-macos.json`을 읽습니다(옛 문구 `KakaoAdHide`로 서명). v2.6.0 릴리스의 파일 그대로이고, 2.5.2는 이 파일로 2.6.0까지 올라온 뒤 `feed-*.json`을 따라갑니다. 2.7.1부터는 광고 자리 목록(`units`)도 다시 서명하지 않습니다.

- 자세한 내용: [docs/update-feed.md](../../docs/update-feed.md#브릿지-버전-260)

## 2.7.0

새 브릿지 파일은 없습니다. 2.7.0부터 릴리스 파일 이름이 `TalkNap.exe`·`TalkNap.dmg`로 바뀌지만, 위 두 브릿지 파일은 v2.5.2·v2.6.0 릴리스의 옛 이름 파일을 가리키므로 그대로 올립니다. 2.6.0은 `feed-*.json`을 옛 저장소 주소로 읽고 GitHub가 새 저장소(`TalkNap`)로 넘겨 줍니다. 그래서 `KakaoAdHide`라는 저장소를 다시 만들지 않습니다(자세한 내용: [docs/update-feed.md](../../docs/update-feed.md#270-이름을-talknap으로)).

## 2.7.1 (`feed-*.json`)

2.6.0과 2.7.0은 `feed-*.json`을 읽습니다. `next-*.json`을 읽는 첫 공개 릴리스가 브릿지 버전이고, 계획은 2.7.1입니다(2.7.1 초안을 버리면 2.7.2가 브릿지 버전).

- 여기에 `feed-*.json`이 없으면 CI는 이번 릴리스를 브릿지 릴리스로 보고 `feed-sign bridge`로 `feed-*.json`을 만듭니다. 그리고 실제 v2.6.0·v2.7.0 exe·앱의 `--verify-update`로 이 파일과 이번 패키지를 받아들이는지 확인합니다.
- **2.7.1(브릿지 릴리스)을 공개한 뒤** 그 릴리스의 `feed-windows.json`·`feed-macos.json` 두 개를 내려받아 여기에 커밋하고, `SHA256SUMS`에 두 줄을 더합니다(같은 커밋). 두 파일 중 하나만 있거나, 공개된 릴리스에 이미 `next-*.json`이 있는데 여기에 `feed-*.json`이 없으면 CI가 멈춥니다(브릿지 릴리스가 두 번 생기지 않게).
- 그 뒤 릴리스는 이 두 파일을 그대로 올리고, 출발점(이 파일의 `version`과 `packaging/via-*.json`의 각 `version`)마다 그 릴리스의 exe·앱이 `--verify-update next-*.json`으로 다음 칸을 받아들이는지 확인합니다.
- 비상구: 브릿지 버전의 `next-*.json` 읽기나 옮기기에 버그가 있으면, 고친 버전을 가리키게 `feed-sign bridge <패키지> <버전> v<버전> <feed.json>`으로 `feed-*.json`을 다시 만들어 바꿀 수 있습니다(서명 키는 사용자가 다룹니다). 커밋한 뒤에는 CI가 해시만 보므로, 커밋하기 전에 브릿지 릴리스가 했던 확인을 손으로 합니다: 실제 v2.6.0(`KakaoAdHide-windows.exe`, `KakaoAdHide-macos.dmg` 안 `KakaoAdHide.app`)과 v2.7.0(`TalkNap.exe`, `TalkNap.dmg` 안 `TalkNap.app`)으로 `--verify-update <새 feed-*.json> <그 버전의 패키지>`가 0으로 끝나는지 봅니다(Windows는 Claude 셸이 아닌 사용자 PowerShell에서). 바꿀 때는 `SHA256SUMS`와 이 문서를 같은 커밋에서 고칩니다. 평소에는 바꾸지 않습니다.
