//! Every translated string of the installer window.
//! `Text` has one field per string, so a language with a missing translation does not compile.

use crate::autostart::AutostartOutcome;
use crate::install::{InstallError, APP_NAME, APP_VERSION};
use crate::lang::Lang;

/// `{app}` stands for the name and version, `{dir}` for the install directory, `{error}` for a system error.
pub struct Text {
    pub title_install: &'static str,
    pub title_uninstall: &'static str,
    pub subtitle: &'static str,
    pub location: &'static str,
    pub browse: &'static str,
    /// Start Menu shortcut, Desktop shortcut, start with Windows, launch when done.
    pub options: [&'static str; 4],
    pub uac_note: &'static str,
    pub uninstall_note: &'static str,
    pub source_note: &'static str,
    pub install: &'static str,
    pub uninstall: &'static str,
    pub close: &'static str,
    pub finish: &'static str,
    done: &'static str,
    done_task: &'static str,
    done_run_key: &'static str,
    pub removed: &'static str,
    still_running: &'static str,
    needs_admin: &'static str,
    folder_error: &'static str,
}

impl Text {
    pub fn installed(&self, autostart: AutostartOutcome) -> String {
        with_app(match autostart {
            AutostartOutcome::Disabled => self.done,
            AutostartOutcome::TaskSchedulerElevated => self.done_task,
            AutostartOutcome::RegistryRunFallback => self.done_run_key,
        })
    }

    pub fn error(&self, error: &InstallError) -> String {
        match error {
            InstallError::StillRunning => self.still_running.into(),
            InstallError::NeedsAdmin(dir) => self.needs_admin.replace("{dir}", &dir.display().to_string()),
            InstallError::Folder(dir, e) => {
                self.folder_error.replace("{error}", e).replace("{dir}", &dir.display().to_string())
            }
            InstallError::Other(e) => e.clone(),
        }
    }
}

pub fn with_app(template: &str) -> String {
    template.replace("{app}", &format!("{APP_NAME} v{APP_VERSION}"))
}

impl Lang {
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

const VI: Text = Text {
    title_install: "Cài đặt {app}",
    title_uninstall: "Gỡ cài đặt {app}",
    subtitle: "Thanh taskbar kính mờ nổi cho Windows 11, cài đặt cố định vào máy",
    location: "Thư mục cài đặt:",
    browse: "Chọn...",
    options: [
        "Tạo shortcut trong Start Menu",
        "Tạo shortcut ngoài Desktop",
        "Chạy cùng Windows khi đăng nhập (xin quyền Quản trị viên UAC)",
        "Mở PuwBar ngay sau khi cài xong",
    ],
    uac_note: "Windows sẽ hiện hộp thoại UAC xin quyền Quản trị viên để đăng ký tác vụ khởi động tức thì (Task Scheduler, độ trễ 0 giây). Nếu từ chối UAC, PuwBar sẽ tự chuyển sang khởi động thường (Registry Run).",
    uninstall_note: "Gỡ cài đặt sẽ dừng PuwBar (khôi phục taskbar gốc Windows 11), xóa tác vụ khởi động cùng Windows (có thể hỏi UAC), xóa shortcut và thư mục:\n\n{dir}",
    source_note: "Bản cài đặt chưa có chữ ký số (Unsigned) · Chỉ tải từ github.com/erikpuw/puwbar",
    install: "Cài đặt",
    uninstall: "Gỡ cài đặt",
    close: "Đóng",
    finish: "Hoàn tất",
    done: "Đã cài đặt thành công {app}!",
    done_task: "Đã cài đặt {app}! Đã bật khởi động tức thì (Task Scheduler + UAC).",
    done_run_key: "Đã cài đặt {app}! (Từ chối UAC, đã dùng khởi động thường Registry Run.)",
    removed: "Đã gỡ cài đặt PuwBar và khôi phục taskbar gốc.",
    still_running: "PuwBar cũ vẫn đang chạy. Hãy thoát PuwBar (Ctrl+Alt+Shift+X) rồi thử lại.",
    needs_admin: "Cần quyền quản trị viên để thay đổi thư mục {dir}.",
    folder_error: "Lỗi với thư mục {dir}: {error}",
};

const EN: Text = Text {
    title_install: "Install {app}",
    title_uninstall: "Uninstall {app}",
    subtitle: "Floating frosted glass taskbar for Windows 11, per-user installation",
    location: "Install location:",
    browse: "Browse...",
    options: [
        "Create Start Menu shortcut",
        "Create Desktop shortcut",
        "Start with Windows at logon (requests Administrator UAC)",
        "Launch PuwBar after installation",
    ],
    uac_note: "Windows will show a UAC prompt to register a zero-delay Task Scheduler logon task (HighestAvailable). If declined, PuwBar falls back to standard Registry Run.",
    uninstall_note: "Uninstalling will stop PuwBar (restoring the native Windows 11 taskbar), remove startup tasks (may prompt UAC), shortcuts, and:\n\n{dir}",
    source_note: "Unsigned installer build · Download only from github.com/erikpuw/puwbar",
    install: "Install",
    uninstall: "Uninstall",
    close: "Cancel",
    finish: "Finish",
    done: "{app} installed successfully!",
    done_task: "{app} installed! Zero-delay Task Scheduler startup enabled.",
    done_run_key: "{app} installed! (UAC declined, fell back to Registry Run.)",
    removed: "PuwBar has been uninstalled and the native taskbar restored.",
    still_running: "The old PuwBar is still running. Exit PuwBar (Ctrl+Alt+Shift+X) and try again.",
    needs_admin: "Administrator permission is needed to change the folder {dir}.",
    folder_error: "Problem with the folder {dir}: {error}",
};

const ZH: Text = Text {
    title_install: "安装 {app}",
    title_uninstall: "卸载 {app}",
    subtitle: "适用于 Windows 11 的悬浮毛玻璃任务栏，仅为当前用户安装",
    location: "安装位置：",
    browse: "浏览...",
    options: [
        "创建开始菜单快捷方式",
        "创建桌面快捷方式",
        "登录时随 Windows 启动（需要管理员 UAC 授权）",
        "安装完成后启动 PuwBar",
    ],
    uac_note: "Windows 将显示 UAC 提示，请求管理员权限以注册登录时立即启动的计划任务（零延迟）。如果拒绝，PuwBar 将改用普通启动方式（注册表 Run）。",
    uninstall_note: "卸载将停止 PuwBar（恢复 Windows 11 原生任务栏），并删除开机启动任务（可能出现 UAC 提示）、快捷方式和以下文件夹：\n\n{dir}",
    source_note: "安装程序未经数字签名 · 请仅从 github.com/erikpuw/puwbar 下载",
    install: "安装",
    uninstall: "卸载",
    close: "取消",
    finish: "完成",
    done: "{app} 安装成功！",
    done_task: "{app} 已安装！已启用登录时立即启动（计划任务）。",
    done_run_key: "{app} 已安装！（UAC 被拒绝，已改用注册表 Run 启动。）",
    removed: "PuwBar 已卸载，原生任务栏已恢复。",
    still_running: "旧版 PuwBar 仍在运行。请退出 PuwBar (Ctrl+Alt+Shift+X) 后重试。",
    needs_admin: "更改文件夹 {dir} 需要管理员权限。",
    folder_error: "文件夹 {dir} 出错：{error}",
};

const JA: Text = Text {
    title_install: "{app} のインストール",
    title_uninstall: "{app} のアンインストール",
    subtitle: "Windows 11 用のすりガラス風タスクバー（現在のユーザーのみ）",
    location: "インストール先:",
    browse: "参照...",
    options: [
        "スタートメニューにショートカットを作成",
        "デスクトップにショートカットを作成",
        "サインイン時に Windows と同時に起動（管理者の UAC 許可が必要）",
        "インストール後に PuwBar を起動",
    ],
    uac_note: "サインイン直後に起動するタスクを登録するため、Windows が UAC で管理者の許可を求めます。許可しない場合は、通常の自動起動（レジストリの Run）を使用します。",
    uninstall_note: "PuwBar を停止して Windows 11 標準のタスクバーに戻し、自動起動タスク（UAC が表示される場合があります）、ショートカット、次のフォルダーを削除します:\n\n{dir}",
    source_note: "デジタル署名なし · ダウンロードは github.com/erikpuw/puwbar からのみ",
    install: "インストール",
    uninstall: "アンインストール",
    close: "キャンセル",
    finish: "完了",
    done: "{app} をインストールしました。",
    done_task: "{app} をインストールしました。サインイン直後の自動起動が有効です。",
    done_run_key: "{app} をインストールしました。UAC が許可されなかったため、通常の自動起動を使用します。",
    removed: "PuwBar をアンインストールし、標準のタスクバーに戻しました。",
    still_running: "以前の PuwBar がまだ動作しています。PuwBar を終了 (Ctrl+Alt+Shift+X) してから、もう一度お試しください。",
    needs_admin: "フォルダー {dir} の変更には管理者権限が必要です。",
    folder_error: "フォルダー {dir} でエラーが発生しました: {error}",
};

const KO: Text = Text {
    title_install: "{app} 설치",
    title_uninstall: "{app} 제거",
    subtitle: "Windows 11용 반투명 유리 작업 표시줄, 현재 사용자용 설치",
    location: "설치 위치:",
    browse: "찾아보기...",
    options: [
        "시작 메뉴에 바로 가기 만들기",
        "바탕 화면에 바로 가기 만들기",
        "로그인할 때 Windows와 함께 시작 (관리자 UAC 권한 필요)",
        "설치 후 PuwBar 실행",
    ],
    uac_note: "로그인 직후 바로 시작되는 작업을 등록하기 위해 Windows에서 UAC 관리자 권한을 요청합니다. 거부하면 PuwBar는 일반 시작 방식(레지스트리 Run)을 사용합니다.",
    uninstall_note: "PuwBar를 중지하여 Windows 11 기본 작업 표시줄을 복원하고, 시작 작업(UAC가 표시될 수 있음), 바로 가기 및 다음 폴더를 삭제합니다:\n\n{dir}",
    source_note: "디지털 서명 없음 · github.com/erikpuw/puwbar 에서만 다운로드하세요",
    install: "설치",
    uninstall: "제거",
    close: "취소",
    finish: "마침",
    done: "{app} 설치를 완료했습니다!",
    done_task: "{app} 설치 완료! 로그인 직후 바로 시작되도록 설정했습니다.",
    done_run_key: "{app} 설치 완료! (UAC가 거부되어 일반 시작 방식을 사용합니다.)",
    removed: "PuwBar를 제거하고 기본 작업 표시줄을 복원했습니다.",
    still_running: "이전 PuwBar가 아직 실행 중입니다. PuwBar를 종료(Ctrl+Alt+Shift+X)한 후 다시 시도하세요.",
    needs_admin: "{dir} 폴더를 변경하려면 관리자 권한이 필요합니다.",
    folder_error: "{dir} 폴더 오류: {error}",
};

const TH: Text = Text {
    title_install: "ติดตั้ง {app}",
    title_uninstall: "ถอนการติดตั้ง {app}",
    subtitle: "แถบงานกระจกฝ้าแบบลอยสำหรับ Windows 11 ติดตั้งเฉพาะผู้ใช้ปัจจุบัน",
    location: "ตำแหน่งที่ติดตั้ง:",
    browse: "เรียกดู...",
    options: [
        "สร้างทางลัดในเมนูเริ่ม",
        "สร้างทางลัดบนเดสก์ท็อป",
        "เริ่มพร้อม Windows เมื่อลงชื่อเข้าใช้ (ขอสิทธิ์ผู้ดูแลระบบผ่าน UAC)",
        "เปิด PuwBar หลังติดตั้งเสร็จ",
    ],
    uac_note: "Windows จะแสดงหน้าต่าง UAC เพื่อขอสิทธิ์ผู้ดูแลระบบสำหรับสร้างงานที่เริ่มทันทีเมื่อลงชื่อเข้าใช้ หากปฏิเสธ PuwBar จะใช้การเริ่มแบบปกติแทน (Registry Run)",
    uninstall_note: "การถอนการติดตั้งจะหยุด PuwBar (คืนแถบงานเดิมของ Windows 11) ลบงานเริ่มพร้อม Windows (อาจมีหน้าต่าง UAC) ลบทางลัด และโฟลเดอร์:\n\n{dir}",
    source_note: "ตัวติดตั้งไม่มีลายเซ็นดิจิทัล · ดาวน์โหลดจาก github.com/erikpuw/puwbar เท่านั้น",
    install: "ติดตั้ง",
    uninstall: "ถอนการติดตั้ง",
    close: "ยกเลิก",
    finish: "เสร็จสิ้น",
    done: "ติดตั้ง {app} สำเร็จแล้ว!",
    done_task: "ติดตั้ง {app} แล้ว! เปิดใช้การเริ่มทันทีเมื่อลงชื่อเข้าใช้แล้ว",
    done_run_key: "ติดตั้ง {app} แล้ว! (UAC ถูกปฏิเสธ จึงใช้การเริ่มแบบปกติแทน)",
    removed: "ถอนการติดตั้ง PuwBar และคืนแถบงานเดิมแล้ว",
    still_running: "PuwBar ตัวเดิมยังทำงานอยู่ ออกจาก PuwBar (Ctrl+Alt+Shift+X) แล้วลองอีกครั้ง",
    needs_admin: "ต้องใช้สิทธิ์ผู้ดูแลระบบเพื่อเปลี่ยนแปลงโฟลเดอร์ {dir}",
    folder_error: "เกิดปัญหากับโฟลเดอร์ {dir}: {error}",
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn every_placeholder_is_filled_in_every_language() {
        let dir = PathBuf::from(r"C:\Apps\PuwBar");
        for lang in Lang::ALL {
            let t = lang.text();
            for s in [t.title_install, t.title_uninstall, t.done, t.done_task, t.done_run_key] {
                let s = with_app(s);
                assert!(s.contains(APP_VERSION) && !s.contains('{'), "{lang:?}: {s}");
            }
            assert!(t.uninstall_note.contains("{dir}"), "{lang:?}");
            let needs_admin = t.error(&InstallError::NeedsAdmin(dir.clone()));
            let folder = t.error(&InstallError::Folder(dir.clone(), "disk full".into()));
            assert!(needs_admin.contains(r"C:\Apps\PuwBar") && !needs_admin.contains('{'), "{lang:?}");
            assert!(folder.contains(r"C:\Apps\PuwBar") && folder.contains("disk full"), "{lang:?}");
        }
    }
}
