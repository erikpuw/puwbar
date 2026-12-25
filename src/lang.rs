//! UI languages and every translated string of the tray menu and the settings window.
//! `Text` has one field per string, so a language with a missing translation does not compile.

use windows::core::{w, PCWSTR};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Lang {
    Vi,
    En,
    Zh,
    Ja,
    Ko,
    Th,
}

impl Lang {
    /// Every language, in the order the settings window lists them.
    pub const ALL: [Lang; 6] = [Lang::Vi, Lang::En, Lang::Zh, Lang::Ja, Lang::Ko, Lang::Th];

    /// Registry code.
    pub fn code(self) -> &'static str {
        match self {
            Lang::Vi => "vi",
            Lang::En => "en",
            Lang::Zh => "zh",
            Lang::Ja => "ja",
            Lang::Ko => "ko",
            Lang::Th => "th",
        }
    }

    /// Unknown or missing codes fall back to Vietnamese.
    pub fn parse(code: &str) -> Lang {
        let code = code.trim();
        Lang::ALL.into_iter().find(|l| l.code().eq_ignore_ascii_case(code)).unwrap_or(Lang::Vi)
    }

    /// The language's own name.
    pub fn name(self) -> &'static str {
        match self {
            Lang::Vi => "Tiếng Việt",
            Lang::En => "English",
            Lang::Zh => "简体中文",
            Lang::Ja => "日本語",
            Lang::Ko => "한국어",
            Lang::Th => "ไทย",
        }
    }

    /// DirectWrite locale: picks the fallback font, and the right glyph shapes for Han characters.
    pub fn locale(self) -> PCWSTR {
        match self {
            Lang::Vi => w!("vi-VN"),
            Lang::En => w!("en-US"),
            Lang::Zh => w!("zh-CN"),
            Lang::Ja => w!("ja-JP"),
            Lang::Ko => w!("ko-KR"),
            Lang::Th => w!("th-TH"),
        }
    }

    pub fn text(self) -> &'static Text {
        match self {
            Lang::Vi => &VI,
            Lang::En => &EN,
            Lang::Zh => &ZH,
            Lang::Ja => &JA,
            Lang::Ko => &KO,
            Lang::Th => &TH,
        }
    }
}

/// `{on}` and `{total}` in the two count strings are filled in by `count`.
pub(crate) struct Text {
    // Tray icon
    pub tray_tip: &'static str,
    pub menu_settings: &'static str,
    pub about_title: &'static str,
    pub about_body: &'static str,
    pub author: &'static str,
    pub exit: &'static str,
    // Page names and hints
    pub version: &'static str,
    pub overview: &'static str,
    pub overview_hint: &'static str,
    pub look: &'static str,
    pub look_hint: &'static str,
    pub surfaces: &'static str,
    pub surfaces_hint: &'static str,
    pub system: &'static str,
    pub system_hint: &'static str,
    pub about: &'static str,
    // Overview
    pub surfaces_card: &'static str,
    pub surfaces_on: &'static str,
    pub surfaces_count: &'static str,
    pub language: &'static str,
    pub quick_toggles: &'static str,
    pub autostart: &'static str,
    pub glass_start: &'static str,
    pub glass_control_center: &'static str,
    pub interactive: &'static str,
    // Look
    /// Name and description of each taskbar style, in style order.
    pub styles: [(&'static str, &'static str); 7],
    pub glass_effects: &'static str,
    pub tone: &'static str,
    pub tone_system: &'static str,
    pub tone_light: &'static str,
    pub tone_dark: &'static str,
    pub darkness: &'static str,
    pub blur: &'static str,
    pub extras: &'static str,
    pub merge_tray: &'static str,
    pub split_tray: &'static str,
    // Glass surfaces
    pub system_windows: &'static str,
    /// One name per entry of `tap::SURFACE_BITS`, in the same order.
    pub surface_names: [&'static str; 8],
    // System
    pub autostart_hint: &'static str,
    pub reapply: &'static str,
    // About
    pub bullets: [&'static str; 6],
    pub coffee: &'static str,
    pub open_github: &'static str,
    pub donate: &'static str,
}

/// Fills the `{on}` and `{total}` placeholders.
pub(crate) fn count(template: &str, on: usize, total: usize) -> String {
    template.replace("{on}", &on.to_string()).replace("{total}", &total.to_string())
}

const VI: Text = Text {
    tray_tip: "PuwBar — Taskbar kính mờ",
    menu_settings: "Cài đặt PuwBar...",
    about_title: "Giới thiệu PuwBar",
    about_body: "Tùy biến thanh taskbar gốc Windows 11 thành các cụm kính mờ nổi, giữ nguyên toàn bộ tính năng và system tray gốc.",
    author: "Tác giả",
    exit: "Thoát PuwBar",
    version: "Phiên bản",
    overview: "Tổng quan",
    overview_hint: "Tình trạng hiện tại của PuwBar. Bấm một thẻ để chỉnh phần đó.",
    look: "Giao diện",
    look_hint: "Chọn kiểu taskbar. Áp dụng ngay, không cần khởi động lại.",
    surfaces: "Bề mặt kính",
    surfaces_hint: "Chọn các cửa sổ hệ thống được phủ kính.",
    system: "Hệ thống",
    system_hint: "Cách PuwBar chạy trên máy này.",
    about: "Giới thiệu",
    surfaces_card: "Khu vực kính",
    surfaces_on: "{on} trên {total} khu vực kính đang bật",
    surfaces_count: "{on} trên {total}",
    language: "Ngôn ngữ",
    quick_toggles: "Bật nhanh",
    autostart: "Khởi động cùng Windows",
    glass_start: "Kính cho Start Menu",
    glass_control_center: "Kính cho Control Center",
    interactive: "Hiệu ứng tương tác kính",
    styles: [
        ("Kính mờ nổi", "Kính nổi có blur và ánh sáng bề mặt."),
        ("Kính trong suốt", "Kính nổi không blur, có ánh sáng bề mặt."),
        ("Phản chiếu", "Không nền, không viền, icon phản chiếu."),
        ("Kính mờ phẳng", "Kính phẳng, viền mảnh, không bóng đổ."),
        ("Trong suốt hoàn toàn", "Taskbar gốc Windows, bỏ nền và viền."),
        ("Windows 11", "Màu Windows 11 gốc, bo góc mềm, không trong suốt."),
        ("Liquid Glass", "Kính lỏng, nền khúc xạ ở viền."),
    ],
    glass_effects: "Hiệu ứng kính",
    tone: "Chế độ màu",
    tone_system: "Hệ thống",
    tone_light: "Sáng",
    tone_dark: "Tối",
    darkness: "Độ tối kính",
    blur: "Độ mờ kính",
    extras: "Tính năng thêm",
    merge_tray: "Gộp System Tray vào taskbar",
    split_tray: "Chia từng ô System Tray",
    system_windows: "Cửa sổ hệ thống",
    surface_names: [
        "Start Menu",
        "Tìm kiếm",
        "Control Center",
        "Thông báo",
        "Lịch",
        "Jump List",
        "Tooltip",
        "Xem trước cửa sổ",
    ],
    autostart_hint: "Cần quyền quản trị một lần để tạo tác vụ.",
    reapply: "Áp dụng lại giao diện",
    bullets: [
        "Chia taskbar thành các cụm kính nổi, giữ nguyên chức năng gốc",
        "Bảy kiểu giao diện, từ kính mờ tới Windows 11 gốc",
        "Phủ kính cho Start, Quick Settings, Thông báo, Lịch, Jump List",
        "Taskbar ngang hoặc dọc, căn giữa hoặc căn trái",
        "Thoát PuwBar là taskbar trở về nguyên bản",
        "Nhẹ, viết bằng Rust và C++, không WebView",
    ],
    coffee: "Thấy PuwBar có ích thì mời tác giả một ly cà phê.",
    open_github: "Mở GitHub",
    donate: "Ủng hộ PayPal",
};

const EN: Text = Text {
    tray_tip: "PuwBar — Frosted glass taskbar",
    menu_settings: "PuwBar settings...",
    about_title: "About PuwBar",
    about_body: "Styles the native Windows 11 taskbar into floating frosted glass pills while keeping all native taskbar and system tray features.",
    author: "Author",
    exit: "Exit PuwBar",
    version: "Version",
    overview: "Overview",
    overview_hint: "How PuwBar is set up now. Click a card to change that part.",
    look: "Look",
    look_hint: "Pick the taskbar style. It applies at once, no restart.",
    surfaces: "Glass surfaces",
    surfaces_hint: "Choose which system windows get the glass.",
    system: "System",
    system_hint: "How PuwBar runs on this PC.",
    about: "About",
    surfaces_card: "Glass surfaces",
    surfaces_on: "{on} of {total} glass surfaces on",
    surfaces_count: "{on} of {total}",
    language: "Language",
    quick_toggles: "Quick toggles",
    autostart: "Start with Windows",
    glass_start: "Glass for Start Menu",
    glass_control_center: "Glass for Control Center",
    interactive: "Interactive glass effects",
    styles: [
        ("Floating frosted", "Floating glass with blur and surface sheen."),
        ("Crystal clear", "Floating glass without blur, lit surface."),
        ("Reflection", "No fill, no rim, icons reflect on the floor."),
        ("Flat frosted", "Flat glass, hairline rim, no shadow."),
        ("Fully transparent", "Native Windows taskbar, no fill or border."),
        ("Windows 11", "Native Windows 11 color, soft rounded pill."),
        ("Liquid Glass", "Liquid glass, the backdrop bends at the rim."),
    ],
    glass_effects: "Glass effects",
    tone: "Glass tone",
    tone_system: "System",
    tone_light: "Light",
    tone_dark: "Dark",
    darkness: "Glass darkness",
    blur: "Glass blur",
    extras: "Extra features",
    merge_tray: "Merge System Tray into taskbar",
    split_tray: "Split System Tray into pills",
    system_windows: "System windows",
    surface_names: [
        "Start Menu",
        "Search",
        "Control Center",
        "Notifications",
        "Calendar",
        "Jump List",
        "Tooltip",
        "Window previews",
    ],
    autostart_hint: "Needs admin rights once to create the task.",
    reapply: "Reapply taskbar glass",
    bullets: [
        "Splits the taskbar into floating glass pills, native features kept",
        "Seven styles, from frosted glass to native Windows 11",
        "Glass on Start, Quick Settings, Notifications, Calendar, Jump List",
        "Horizontal or vertical taskbar, centered or left-aligned",
        "Quit PuwBar and the taskbar goes back to stock",
        "Light, written in Rust and C++, no WebView",
    ],
    coffee: "If PuwBar helps, buy the author a coffee.",
    open_github: "Open GitHub",
    donate: "Donate (PayPal)",
};

const ZH: Text = Text {
    tray_tip: "PuwBar — 毛玻璃任务栏",
    menu_settings: "PuwBar 设置...",
    about_title: "关于 PuwBar",
    about_body: "将 Windows 11 原生任务栏变为悬浮的毛玻璃胶囊，同时保留任务栏和系统托盘的全部原生功能。",
    author: "作者",
    exit: "退出 PuwBar",
    version: "版本",
    overview: "概览",
    overview_hint: "PuwBar 的当前状态。点击卡片即可调整对应项目。",
    look: "外观",
    look_hint: "选择任务栏样式，立即生效，无需重启。",
    surfaces: "玻璃界面",
    surfaces_hint: "选择哪些系统窗口使用玻璃效果。",
    system: "系统",
    system_hint: "PuwBar 在这台电脑上的运行方式。",
    about: "关于",
    surfaces_card: "玻璃界面",
    surfaces_on: "已启用 {on}/{total} 个玻璃界面",
    surfaces_count: "{on}/{total}",
    language: "语言",
    quick_toggles: "快捷开关",
    autostart: "开机时启动",
    glass_start: "开始菜单玻璃效果",
    glass_control_center: "控制中心玻璃效果",
    interactive: "玻璃交互效果",
    styles: [
        ("悬浮毛玻璃", "悬浮玻璃，带模糊和表面光泽。"),
        ("透明玻璃", "悬浮玻璃，无模糊，带表面光泽。"),
        ("倒影", "无背景、无边框，图标带倒影。"),
        ("平面毛玻璃", "平面玻璃，细边框，无阴影。"),
        ("完全透明", "Windows 原生任务栏，去除背景和边框。"),
        ("Windows 11", "Windows 11 原生颜色，柔和圆角，不透明。"),
        ("Liquid Glass", "液态玻璃，背景在边缘处折射。"),
    ],
    glass_effects: "玻璃效果",
    tone: "颜色模式",
    tone_system: "跟随系统",
    tone_light: "浅色",
    tone_dark: "深色",
    darkness: "玻璃暗度",
    blur: "玻璃模糊度",
    extras: "更多功能",
    merge_tray: "将系统托盘并入任务栏",
    split_tray: "将系统托盘拆分为独立胶囊",
    system_windows: "系统窗口",
    surface_names: [
        "开始菜单",
        "搜索",
        "控制中心",
        "通知",
        "日历",
        "跳转列表",
        "工具提示",
        "窗口预览",
    ],
    autostart_hint: "创建计划任务时需要一次管理员权限。",
    reapply: "重新应用玻璃效果",
    bullets: [
        "将任务栏拆分为悬浮玻璃胶囊，保留原生功能",
        "七种样式，从毛玻璃到 Windows 11 原生外观",
        "支持开始菜单、快速设置、通知、日历和跳转列表",
        "任务栏可横向或纵向，居中或靠左对齐",
        "退出 PuwBar 后任务栏即恢复原样",
        "轻量，使用 Rust 和 C++ 编写，不含 WebView",
    ],
    coffee: "如果觉得 PuwBar 有用，欢迎请作者喝杯咖啡。",
    open_github: "打开 GitHub",
    donate: "PayPal 赞助",
};

const JA: Text = Text {
    tray_tip: "PuwBar — すりガラスのタスクバー",
    menu_settings: "PuwBar の設定...",
    about_title: "PuwBar について",
    about_body: "Windows 11 標準のタスクバーを、浮かんだすりガラスのピルに変えます。タスクバーとシステムトレイの標準機能はすべてそのまま使えます。",
    author: "作者",
    exit: "PuwBar を終了",
    version: "バージョン",
    overview: "概要",
    overview_hint: "PuwBar の現在の状態です。カードをクリックすると変更できます。",
    look: "外観",
    look_hint: "タスクバーのスタイルを選択します。再起動なしですぐに反映されます。",
    surfaces: "ガラスの適用先",
    surfaces_hint: "ガラスを適用するシステムウィンドウを選択します。",
    system: "システム",
    system_hint: "この PC での PuwBar の動作を設定します。",
    about: "情報",
    surfaces_card: "ガラスの適用先",
    surfaces_on: "ガラス適用中: {total} か所中 {on} か所",
    surfaces_count: "{on} / {total}",
    language: "言語",
    quick_toggles: "クイック設定",
    autostart: "Windows と同時に起動",
    glass_start: "スタートメニューをガラスにする",
    glass_control_center: "コントロールセンターをガラスにする",
    interactive: "ガラスのインタラクション効果",
    styles: [
        ("フローティング", "ぼかしと光沢のある浮いたガラス。"),
        ("クリアガラス", "ぼかしなし、光沢のある浮いたガラス。"),
        ("リフレクション", "背景も枠もなく、アイコンが映り込む。"),
        ("フラットすりガラス", "平らなガラス、細い枠、影なし。"),
        ("完全に透明", "標準タスクバーの背景と枠を非表示。"),
        ("Windows 11", "Windows 11 標準色、角丸、不透明。"),
        ("Liquid Glass", "縁で背景が屈折する液体ガラス。"),
    ],
    glass_effects: "ガラス効果",
    tone: "カラーモード",
    tone_system: "システム",
    tone_light: "ライト",
    tone_dark: "ダーク",
    darkness: "ガラスの暗さ",
    blur: "ガラスのぼかし",
    extras: "その他の機能",
    merge_tray: "システムトレイをタスクバーに統合",
    split_tray: "システムトレイを項目ごとに分割",
    system_windows: "システムウィンドウ",
    surface_names: [
        "スタートメニュー",
        "検索",
        "コントロールセンター",
        "通知",
        "カレンダー",
        "ジャンプリスト",
        "ツールヒント",
        "ウィンドウのプレビュー",
    ],
    autostart_hint: "タスクの作成時に一度だけ管理者権限が必要です。",
    reapply: "ガラスを再適用",
    bullets: [
        "タスクバーを浮かんだガラスに分割、標準機能はそのまま",
        "すりガラスから Windows 11 標準まで 7 種類のスタイル",
        "スタート、クイック設定、通知、カレンダーなどにも対応",
        "タスクバーは横でも縦でも、中央揃えでも左揃えでも",
        "PuwBar を終了すればタスクバーは元どおり",
        "Rust と C++ 製で軽量、WebView 不使用",
    ],
    coffee: "PuwBar が役に立ったら、作者にコーヒーをおごってください。",
    open_github: "GitHub を開く",
    donate: "PayPal で支援",
};

const KO: Text = Text {
    tray_tip: "PuwBar — 반투명 유리 작업 표시줄",
    menu_settings: "PuwBar 설정...",
    about_title: "PuwBar 정보",
    about_body: "Windows 11 기본 작업 표시줄을 떠 있는 반투명 유리 모양으로 바꿉니다. 작업 표시줄과 시스템 트레이의 기본 기능은 모두 그대로 유지됩니다.",
    author: "제작자",
    exit: "PuwBar 종료",
    version: "버전",
    overview: "개요",
    overview_hint: "PuwBar의 현재 상태입니다. 카드를 클릭하면 해당 항목을 변경할 수 있습니다.",
    look: "모양",
    look_hint: "작업 표시줄 스타일을 선택하세요. 다시 시작하지 않아도 바로 적용됩니다.",
    surfaces: "유리 적용 영역",
    surfaces_hint: "유리 효과를 적용할 시스템 창을 선택하세요.",
    system: "시스템",
    system_hint: "이 PC에서 PuwBar가 실행되는 방식입니다.",
    about: "정보",
    surfaces_card: "유리 적용 영역",
    surfaces_on: "유리 영역 {total}개 중 {on}개 켜짐",
    surfaces_count: "{total}개 중 {on}개",
    language: "언어",
    quick_toggles: "빠른 설정",
    autostart: "Windows 시작 시 실행",
    glass_start: "시작 메뉴에 유리 적용",
    glass_control_center: "제어 센터에 유리 적용",
    interactive: "유리 상호 작용 효과",
    styles: [
        ("떠 있는 반투명 유리", "흐림 효과와 표면 광택이 있는 유리."),
        ("투명 유리", "흐림 없이 표면 광택만 있는 유리."),
        ("반사", "배경과 테두리 없이 아이콘이 반사됨."),
        ("평면 반투명 유리", "평평한 유리, 얇은 테두리, 그림자 없음."),
        ("완전 투명", "기본 작업 표시줄에서 배경과 테두리 제거."),
        ("Windows 11", "Windows 11 기본 색상, 둥근 모서리, 불투명."),
        ("Liquid Glass", "가장자리에서 배경이 굴절되는 액체 유리."),
    ],
    glass_effects: "유리 효과",
    tone: "색 모드",
    tone_system: "시스템",
    tone_light: "밝게",
    tone_dark: "어둡게",
    darkness: "유리 어둡기",
    blur: "유리 흐림",
    extras: "추가 기능",
    merge_tray: "시스템 트레이를 작업 표시줄에 합치기",
    split_tray: "시스템 트레이를 항목별로 나누기",
    system_windows: "시스템 창",
    surface_names: [
        "시작 메뉴",
        "검색",
        "제어 센터",
        "알림",
        "달력",
        "점프 목록",
        "도구 설명",
        "창 미리 보기",
    ],
    autostart_hint: "작업을 만들 때 관리자 권한이 한 번 필요합니다.",
    reapply: "유리 효과 다시 적용",
    bullets: [
        "작업 표시줄을 떠 있는 유리로 나누고 기본 기능은 그대로 유지",
        "반투명 유리부터 Windows 11 기본까지 7가지 스타일",
        "시작, 빠른 설정, 알림, 달력, 점프 목록에 유리 적용",
        "가로 또는 세로 작업 표시줄, 가운데 또는 왼쪽 맞춤",
        "PuwBar를 종료하면 작업 표시줄이 원래대로 복원",
        "Rust와 C++로 만들어 가볍고 WebView 미사용",
    ],
    coffee: "PuwBar가 도움이 되었다면 제작자에게 커피 한 잔 사 주세요.",
    open_github: "GitHub 열기",
    donate: "PayPal 후원",
};

const TH: Text = Text {
    tray_tip: "PuwBar — แถบงานกระจกฝ้า",
    menu_settings: "การตั้งค่า PuwBar...",
    about_title: "เกี่ยวกับ PuwBar",
    about_body: "เปลี่ยนแถบงานเดิมของ Windows 11 ให้เป็นกระจกฝ้าแบบลอย โดยยังใช้ฟีเจอร์เดิมของแถบงานและถาดระบบได้ครบทุกอย่าง",
    author: "ผู้พัฒนา",
    exit: "ออกจาก PuwBar",
    version: "เวอร์ชัน",
    overview: "ภาพรวม",
    overview_hint: "สถานะปัจจุบันของ PuwBar คลิกการ์ดเพื่อปรับส่วนนั้น",
    look: "รูปลักษณ์",
    look_hint: "เลือกสไตล์แถบงาน มีผลทันที ไม่ต้องรีสตาร์ต",
    surfaces: "พื้นผิวกระจก",
    surfaces_hint: "เลือกหน้าต่างระบบที่จะใช้เอฟเฟกต์กระจก",
    system: "ระบบ",
    system_hint: "วิธีที่ PuwBar ทำงานบนพีซีเครื่องนี้",
    about: "เกี่ยวกับ",
    surfaces_card: "พื้นผิวกระจก",
    surfaces_on: "เปิดกระจกอยู่ {on} จาก {total} ส่วน",
    surfaces_count: "{on} จาก {total}",
    language: "ภาษา",
    quick_toggles: "เปิดปิดด่วน",
    autostart: "เริ่มพร้อม Windows",
    glass_start: "กระจกสำหรับเมนูเริ่ม",
    glass_control_center: "กระจกสำหรับศูนย์ควบคุม",
    interactive: "เอฟเฟกต์กระจกแบบโต้ตอบ",
    styles: [
        ("กระจกฝ้าลอย", "กระจกลอย มีเบลอและแสงบนผิว"),
        ("กระจกใส", "กระจกลอย ไม่เบลอ มีแสงบนผิว"),
        ("เงาสะท้อน", "ไม่มีพื้นหลังและขอบ ไอคอนมีเงาสะท้อน"),
        ("กระจกฝ้าเรียบ", "กระจกเรียบ ขอบบาง ไม่มีเงา"),
        ("โปร่งใสทั้งหมด", "แถบงานเดิมของ Windows ไม่มีพื้นหลังและขอบ"),
        ("Windows 11", "สีเดิมของ Windows 11 มุมโค้งมน ไม่โปร่งใส"),
        ("Liquid Glass", "กระจกเหลว พื้นหลังหักเหที่ขอบ"),
    ],
    glass_effects: "เอฟเฟกต์กระจก",
    tone: "โหมดสี",
    tone_system: "ตามระบบ",
    tone_light: "สว่าง",
    tone_dark: "มืด",
    darkness: "ความเข้มของกระจก",
    blur: "ความเบลอของกระจก",
    extras: "ฟีเจอร์เพิ่มเติม",
    merge_tray: "รวมถาดระบบเข้ากับแถบงาน",
    split_tray: "แยกถาดระบบเป็นส่วน ๆ",
    system_windows: "หน้าต่างระบบ",
    surface_names: [
        "เมนูเริ่ม",
        "ค้นหา",
        "ศูนย์ควบคุม",
        "การแจ้งเตือน",
        "ปฏิทิน",
        "รายการทางลัด",
        "คำแนะนำเครื่องมือ",
        "ตัวอย่างหน้าต่าง",
    ],
    autostart_hint: "ต้องใช้สิทธิ์ผู้ดูแลระบบหนึ่งครั้งเพื่อสร้างงาน",
    reapply: "ใช้เอฟเฟกต์กระจกอีกครั้ง",
    bullets: [
        "แบ่งแถบงานเป็นกระจกลอย โดยคงฟีเจอร์เดิมไว้",
        "เจ็ดสไตล์ ตั้งแต่กระจกฝ้าไปจนถึง Windows 11 แบบเดิม",
        "ใช้กระจกกับเมนูเริ่ม การตั้งค่าด่วน การแจ้งเตือน และปฏิทิน",
        "แถบงานแนวนอนหรือแนวตั้ง จัดกลางหรือชิดซ้าย",
        "ออกจาก PuwBar แล้วแถบงานจะกลับเป็นแบบเดิม",
        "เบา เขียนด้วย Rust และ C++ ไม่ใช้ WebView",
    ],
    coffee: "ถ้า PuwBar มีประโยชน์ เลี้ยงกาแฟผู้พัฒนาสักแก้วได้นะ",
    open_github: "เปิด GitHub",
    donate: "สนับสนุนผ่าน PayPal",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip_and_unknown_falls_back_to_vietnamese() {
        for lang in Lang::ALL {
            assert_eq!(Lang::parse(lang.code()), lang);
            assert_eq!(Lang::parse(&lang.code().to_uppercase()), lang);
        }
        assert_eq!(Lang::parse(""), Lang::Vi);
        assert_eq!(Lang::parse("xx"), Lang::Vi);
    }

    #[test]
    fn count_strings_have_both_placeholders_and_tray_tips_fit() {
        for lang in Lang::ALL {
            let t = lang.text();
            for s in [t.surfaces_on, t.surfaces_count] {
                let filled = count(s, 3, 8);
                assert!(filled.contains('3') && filled.contains('8') && !filled.contains('{'), "{lang:?}: {filled}");
            }
            // NOTIFYICONDATAW::szTip holds 128 UTF-16 units with the terminator.
            assert!(t.tray_tip.encode_utf16().count() < 128, "{lang:?}");
        }
    }
}
