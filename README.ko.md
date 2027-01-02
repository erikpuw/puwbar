<p align="center">
  <img src="assets/puwbar.png" width="96" alt="PuwBar 아이콘">
</p>

<h1 align="center">PuwBar</h1>

<p align="center"><b>Windows 11을 위한 유리 작업 표시줄.</b></p>

<p align="center">
  Windows 작업 표시줄을 떠 있는 유리로 바꾸고, 시작 메뉴와 빠른 설정, 각종 메뉴도 같은 유리로 맞춥니다.<br>
  무료 오픈 소스이며 설치 파일은 1MB가 되지 않습니다.
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.vi.md">Tiếng Việt</a> · <a href="README.zh-CN.md">简体中文</a> · <b>한국어</b> · <a href="README.ja.md">日本語</a> · <a href="README.th.md">ไทย</a> · <a href="README.es.md">Español</a> · <a href="README.pt.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.ru.md">Русский</a> · <a href="README.fr.md">Français</a> · <a href="https://github.com/erikpuw/puwbar/releases/latest"><img src="https://img.shields.io/github/v/release/erikpuw/puwbar?label=%EC%B5%9C%EC%8B%A0%20%EB%B2%84%EC%A0%84" alt="최신 버전" valign="middle"></a></p>

<p align="center"><img src="assets/readme/tour.webp" width="100%" alt="나란히 놓인 두 데스크톱, 왼쪽은 Liquid Glass, 오른쪽은 유리 끔: 작업 표시줄 뒤로 페이지가 스크롤된 다음 빠른 설정과 달력이 열림"></p>

<p align="center"><sub>같은 작업 표시줄의 두 가지 모습입니다. 왼쪽은 <b>Liquid Glass</b>, 오른쪽은 유리를 끈 상태(<b>Windows 11</b> 스타일)입니다. <b>설정 → 모양</b>에서 바꿀 수 있습니다.</sub></p>

> **제작자의 배포처에서만 다운로드하세요.** PuwBar는 [github.com/erikpuw/puwbar](https://github.com/erikpuw/puwbar)에서만 배포됩니다. 다른 사이트의 파일은 변조되었을 수 있습니다.

[설치](#설치) · [유리](#유리) · [7가지 스타일](#7가지-스타일) · [메뉴에도 같은 유리](#메뉴에도-같은-유리) · [시스템 트레이](#시스템-트레이) · [위젯](#위젯) · [알아두기](#알아두기) · [빌드](#빌드)

## 설치

1. [최신 버전](https://github.com/erikpuw/puwbar/releases/latest)에서 `puwbar-setup-v*-x64.exe`를 받아 실행합니다.
2. 시스템 트레이의 PuwBar 아이콘을 클릭해 **설정**을 엽니다.

Windows 11(x64)이 필요합니다. 작업 표시줄 모양을 바꾸는 Windhawk 모드를 쓰고 있다면 먼저 끄세요. 그대로 두면 서로 충돌합니다.

## 유리

기본 스타일인 **떠 있는 반투명 유리**는 작업 표시줄 뒤의 화면을 흐리게 합니다. **Liquid Glass**는 여기에 더해 렌즈처럼 가장자리의 배경을 휘게 하고, 포인터가 가까워지면 테두리가 밝아지며 클릭하면 물결이 입니다. 유리가 넓을수록 더 두꺼워 보이고, 테두리의 빛은 배경과 움직임에 따라 방향이 바뀝니다. Windows의 투명 효과를 끄면 Liquid Glass가 단색으로 바뀝니다.

<p align="center"><img src="assets/readme/glass.webp" width="100%" alt="작업 표시줄 확대: 진한 녹색 띠가 왼쪽 반투명 유리 아래에서는 부드러워지고 오른쪽 Liquid Glass 가장자리에서는 휘어짐"></p>

어둡기, 흐림, 색 모드(시스템, 밝게, 어둡게)를 작업 표시줄과 메뉴에 따로 설정할 수 있습니다.

## 7가지 스타일

**설정 → 모양**에서 고르면 바로 바뀝니다.

<table>
<tr>
<td colspan="2" valign="top"><img src="assets/readme/style-liquid-glass.webp" width="100%" alt="Liquid Glass 스타일"><br><b>Liquid Glass</b><br>가장자리가 배경을 휘게 하고 그 색을 머금습니다. 주 모니터에만 표시되며 일부 화면 녹화 프로그램에는 찍히지 않습니다.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-frosted.webp" alt="떠 있는 반투명 유리 스타일"><br><b>떠 있는 반투명 유리(기본)</b><br>옅은 흐림에 부드러운 그림자와 은은한 광택.</td>
<td width="50%" valign="top"><img src="assets/readme/style-clear.webp" alt="투명 유리 스타일"><br><b>투명 유리</b><br>배경은 선명하게 두고 유리 테두리만 더합니다.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-flat.webp" alt="평면 반투명 유리 스타일"><br><b>평면 반투명 유리</b><br>흐림에 얇은 테두리와 얇은 그림자.</td>
<td width="50%" valign="top"><img src="assets/readme/style-reflection.webp" alt="반사 스타일"><br><b>반사</b><br>배경과 테두리가 없고 아이콘이 아래에 비칩니다.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/style-transparent.webp" alt="완전 투명 스타일"><br><b>완전 투명</b><br>기본 작업 표시줄에서 배경과 구분선을 뺀 모습.</td>
<td width="50%" valign="top"><img src="assets/readme/style-windows-11.webp" alt="Windows 11 스타일"><br><b>Windows 11</b><br>유리 없음. Windows 색상에 둥근 모서리.</td>
</tr>
</table>

## 메뉴에도 같은 유리

메뉴와 패널에도 반투명 유리를 적용할 수 있습니다. **설정 → 유리 적용 영역**에서 하나씩 켜고 끄세요.

<table>
<tr>
<td width="50%" valign="top"><img src="assets/readme/glass-start.webp" alt="유리를 적용한 시작 메뉴"><br><b>시작 메뉴</b>와 검색</td>
<td width="50%" valign="top"><img src="assets/readme/glass-quick-settings.webp" alt="유리를 적용한 빠른 설정"><br><b>빠른 설정</b></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="assets/readme/glass-calendar.webp" alt="유리를 적용한 달력"><br><b>알림</b>과 <b>달력</b></td>
<td width="50%" valign="top"><img src="assets/readme/glass-jump-list.webp" alt="유리를 적용한 점프 목록"><br><b>점프 목록</b>, 오른쪽 클릭 메뉴, 도구 설명, 창 미리 보기</td>
</tr>
</table>

## 시스템 트레이

트레이를 작업 표시줄에 합치거나, 묶음으로 나누거나, 둘 다 할 수 있습니다.

<p align="center"><img src="assets/readme/tray.webp" width="100%" alt="위: 앱과 트레이를 하나로 합친 모습. 아래: 같은 표시줄을 묶음으로 나눈 모습"></p>

<p align="center"><sub>위: 합치기. 아래: 합친 뒤 나누기.</sub></p>

## 위젯

작업 표시줄 옆에서 CPU, 메모리, 네트워크, 그래픽 사용량과 드라이브별 남은 공간을 바로 확인합니다. CPU, RAM, 네트워크, 그래픽을 클릭하면 상세 팝업이 열리고 닫을 때 메모리를 정리합니다.

<p align="center"><img src="assets/readme/widgets.webp" width="100%" alt="작업 표시줄 위젯과 위에 열린 Liquid Glass CPU 상세 팝업"></p>

<p align="center"><sub>원형 링 스타일과 Liquid Glass CPU 상세 팝업.</sub></p>

<p align="center"><img src="assets/readme/widgets-styles.webp" width="100%" alt="네 가지 컴팩트 위젯 스타일: 원형 링, 사각 링, 사각 숫자, 원형 숫자"></p>

<p align="center"><sub>위에서부터 원형 링, 사각 링, 사각 숫자, 원형 숫자입니다. <b>설정 → 위젯</b>에서 컴팩트 레이아웃을 끄면 이전 가로 텍스트로 돌아갑니다.</sub></p>

## 알아두기

| | |
|---|---|
| **가벼움** | 메모리를 아주 적게 쓰고, 대기 중에는 CPU를 거의 쓰지 않습니다. |
| **Windows 기능** | 트레이 아이콘, 숨겨진 아이콘, 오른쪽 클릭 메뉴, 시작 메뉴, 창 미리 보기는 평소처럼 작동합니다. |
| **위치** | Windows 설정을 따르며, 화면의 어느 가장자리에서든 왼쪽 또는 가운데 맞춤으로 쓸 수 있습니다. |
| **위젯** | 프로세서, 메모리, 네트워크, 그래픽 사용량과 드라이브별 남은 공간을 작업 표시줄 옆 유리에 표시합니다. 항목마다 유리가 따로 있습니다. 기본값은 꺼짐입니다. **설정 → 위젯**에서 하나씩 켤 수 있습니다. 작업 표시줄에 자리가 없으면 하나씩 숨겨집니다. 화면 왼쪽이나 오른쪽에 있을 때도 숨겨집니다. |
| **언어** | 베트남어, 영어, 중국어(간체), 일본어, 한국어, 태국어, 스페인어, 포르투갈어, 독일어, 러시아어, 프랑스어. 새로 설치하면 Windows 표시 언어로 시작하며, **설정 → 시스템**에서 바꿀 수 있습니다. |
| **Windows 시작 시 실행** | 로그인 직후 바로 시작할 수 있도록 관리자 권한을 한 번 요청합니다. 거부해도 조금 늦게 시작될 뿐 자동 실행은 됩니다. |
| **종료** | 트레이 아이콘을 오른쪽 클릭하고 **PuwBar 종료**를 선택하면 기본 작업 표시줄로 돌아갑니다. 아이콘을 누를 수 없다면 `Ctrl+Alt+Shift+X`를 누르세요. |
| **자동 복구** | PuwBar가 비정상 종료되면 기본 작업 표시줄로 돌아간 뒤 PuwBar가 자동으로 다시 시작됩니다. 시작 후 1분 안에 종료되면 다시 시작하지 않습니다. |
| **제거** | Windows 설정의 **설치된 앱**에서 PuwBar를 제거합니다. |

PuwBar는 실행되는 동안 Windows 탐색기 안에서 작동하며 Windows 파일을 바꾸지 않습니다.

## 빌드

Windows 11(x64), Rust stable, MSVC Build Tools, Windows SDK `10.0.26100.0` 이상이 필요합니다.

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
powershell -ExecutionPolicy Bypass -File .\scripts\build-dist.ps1
```

설치 파일은 `dist\puwbar-setup-v<version>-x64.exe`에 만들어집니다.

## 기여자

PuwBar를 개선하는 데 도움을 주신 모든 분께 감사드립니다.

<a href="https://github.com/erikpuw/puwbar/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=erikpuw/puwbar" alt="Contributors" />
</a>

## 후원

PuwBar가 마음에 드셨다면 커피 한 잔 사 주세요: [paypal.me/erikpuw](https://paypal.me/erikpuw)

## 라이선스

[MIT](LICENSE)

<sub>그림은 예시 아이콘을 사용한 것입니다. 실제 앱의 아이콘은 그대로 유지됩니다.</sub>
