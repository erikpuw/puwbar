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
            Lang::Es => &ES,
            Lang::Pt => &PT,
            Lang::De => &DE,
            Lang::Ru => &RU,
            Lang::Fr => &FR,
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

const ES: Text = Text {
    title_install: "Instalar {app}",
    title_uninstall: "Desinstalar {app}",
    subtitle: "Barra de tareas flotante de cristal esmerilado para Windows 11 (por usuario)",
    location: "Ubicación de instalación:",
    browse: "Examinar...",
    options: [
        "Crear acceso directo en el menú Inicio",
        "Crear acceso directo en el Escritorio",
        "Iniciar con Windows al iniciar sesión (solicita UAC de administrador)",
        "Abrir PuwBar al finalizar la instalación",
    ],
    uac_note: "Windows mostrará un aviso de UAC para registrar una tarea de inicio inmediato (Task Scheduler, sin retraso). Si se rechaza, PuwBar usará el inicio estándar (Registro Run).",
    uninstall_note: "La desinstalación detendrá PuwBar (restaurando la barra de tareas nativa de Windows 11), eliminará las tareas de inicio (puede pedir UAC), los accesos directos y:\n\n{dir}",
    source_note: "Instalador sin firma digital · Descarga solo desde github.com/erikpuw/puwbar",
    install: "Instalar",
    uninstall: "Desinstalar",
    close: "Cancelar",
    finish: "Finalizar",
    done: "¡{app} instalado correctamente!",
    done_task: "¡{app} instalado! Inicio inmediato habilitado (Task Scheduler).",
    done_run_key: "¡{app} instalado! (UAC rechazado, se usará el inicio estándar Registro Run.)",
    removed: "PuwBar se ha desinstalado y se ha restaurado la barra de tareas nativa.",
    still_running: "La versión anterior de PuwBar sigue ejecutándose. Sal de PuwBar (Ctrl+Alt+Shift+X) e inténtalo de nuevo.",
    needs_admin: "Se necesitan permisos de administrador para cambiar la carpeta {dir}.",
    folder_error: "Problema con la carpeta {dir}: {error}",
};

const PT: Text = Text {
    title_install: "Instalar {app}",
    title_uninstall: "Desinstalar {app}",
    subtitle: "Barra de tarefas flutuante de vidro fosco para Windows 11 (por usuário)",
    location: "Local de instalação:",
    browse: "Procurar...",
    options: [
        "Criar atalho no menu Iniciar",
        "Criar atalho na Área de Trabalho",
        "Iniciar com o Windows no logon (solicita UAC de administrador)",
        "Abrir o PuwBar após a instalação",
    ],
    uac_note: "O Windows exibirá um aviso de UAC para registrar uma tarefa de inicialização imediata (Task Scheduler, sem atraso). Se recusado, o PuwBar usará a inicialização padrão (Registro Run).",
    uninstall_note: "A desinstalação vai encerrar o PuwBar (restaurando a barra de tarefas nativa do Windows 11), remover as tarefas de inicialização (pode pedir UAC), os atalhos e:\n\n{dir}",
    source_note: "Instalador sem assinatura digital · Baixe apenas em github.com/erikpuw/puwbar",
    install: "Instalar",
    uninstall: "Desinstalar",
    close: "Cancelar",
    finish: "Concluir",
    done: "{app} instalado com sucesso!",
    done_task: "{app} instalado! Inicialização imediata ativada (Task Scheduler).",
    done_run_key: "{app} instalado! (UAC recusado, usando inicialização padrão Registro Run.)",
    removed: "O PuwBar foi desinstalado e a barra de tarefas nativa foi restaurada.",
    still_running: "O PuwBar antigo ainda está em execução. Saia do PuwBar (Ctrl+Alt+Shift+X) e tente novamente.",
    needs_admin: "É necessária permissão de administrador para alterar a pasta {dir}.",
    folder_error: "Problema com a pasta {dir}: {error}",
};

const DE: Text = Text {
    title_install: "{app} installieren",
    title_uninstall: "{app} deinstallieren",
    subtitle: "Schwebende Milchglas-Taskleiste für Windows 11 (pro Benutzer)",
    location: "Installationsort:",
    browse: "Durchsuchen...",
    options: [
        "Verknüpfung im Startmenü erstellen",
        "Verknüpfung auf dem Desktop erstellen",
        "Bei Anmeldung mit Windows starten (erfordert Admin-UAC)",
        "PuwBar nach der Installation starten",
    ],
    uac_note: "Windows zeigt eine UAC-Abfrage an, um eine verzögerungsfreie Anmeldeaufgabe (Task Scheduler) anzulegen. Bei Ablehnung nutzt PuwBar den normalen Autostart (Registry Run).",
    uninstall_note: "Die Deinstallation beendet PuwBar (stellt die native Windows 11-Taskleiste wieder her) und entfernt Startaufgaben (evtl. UAC-Abfrage), Verknüpfungen sowie:\n\n{dir}",
    source_note: "Nicht signiertes Installationsprogramm · Nur von github.com/erikpuw/puwbar laden",
    install: "Installieren",
    uninstall: "Deinstallieren",
    close: "Abbrechen",
    finish: "Fertig",
    done: "{app} wurde erfolgreich installiert!",
    done_task: "{app} installiert! Sofortiger Autostart aktiviert (Task Scheduler).",
    done_run_key: "{app} installiert! (UAC abgelehnt, normaler Autostart über Registry Run.)",
    removed: "PuwBar wurde deinstalliert und die native Taskleiste wiederhergestellt.",
    still_running: "Eine ältere Version von PuwBar läuft noch. Beende PuwBar (Ctrl+Alt+Shift+X) und versuche es erneut.",
    needs_admin: "Administratorrechte sind erforderlich, um den Ordner {dir} zu ändern.",
    folder_error: "Problem mit dem Ordner {dir}: {error}",
};

const RU: Text = Text {
    title_install: "Установить {app}",
    title_uninstall: "Удалить {app}",
    subtitle: "Парящая панель задач из матового стекла для Windows 11 (для текущего пользователя)",
    location: "Папка установки:",
    browse: "Обзор...",
    options: [
        "Создать ярлык в меню «Пуск»",
        "Создать ярлык на рабочем столе",
        "Запускать с Windows при входе (запросит UAC администратора)",
        "Запустить PuwBar после установки",
    ],
    uac_note: "Windows покажет запрос UAC, чтобы создать задачу мгновенного запуска при входе (Task Scheduler, без задержки). При отказе PuwBar использует обычный автозапуск (Registry Run).",
    uninstall_note: "Удаление остановит PuwBar (вернёт стандартную панель задач Windows 11), удалит задачи автозапуска (возможен запрос UAC), ярлыки и папку:\n\n{dir}",
    source_note: "Установщик без цифровой подписи · Скачивайте только с github.com/erikpuw/puwbar",
    install: "Установить",
    uninstall: "Удалить",
    close: "Отмена",
    finish: "Готово",
    done: "{app} успешно установлен!",
    done_task: "{app} установлен! Включён мгновенный автозапуск (Task Scheduler).",
    done_run_key: "{app} установлен! (Отказ в UAC, включён обычный автозапуск Registry Run.)",
    removed: "PuwBar удалён, стандартная панель задач восстановлена.",
    still_running: "Старый PuwBar всё ещё работает. Выйдите из PuwBar (Ctrl+Alt+Shift+X) и повторите попытку.",
    needs_admin: "Нужны права администратора для изменения папки {dir}.",
    folder_error: "Ошибка с папкой {dir}: {error}",
};

const FR: Text = Text {
    title_install: "Installer {app}",
    title_uninstall: "Désinstaller {app}",
    subtitle: "Barre des tâches flottante en verre dépoli pour Windows 11 (par utilisateur)",
    location: "Emplacement d’installation :",
    browse: "Parcourir...",
    options: [
        "Créer un raccourci dans le menu Démarrer",
        "Créer un raccourci sur le Bureau",
        "Lancer avec Windows à la connexion (demande l’UAC administrateur)",
        "Ouvrir PuwBar après l’installation",
    ],
    uac_note: "Windows affichera une invite UAC pour enregistrer une tâche de démarrage immédiat (Task Scheduler, sans délai). En cas de refus, PuwBar utilisera le démarrage standard (Registre Run).",
    uninstall_note: "La désinstallation arrêtera PuwBar (restauration de la barre des tâches native de Windows 11), supprimera les tâches de démarrage (UAC possible), les raccourcis et :\n\n{dir}",
    source_note: "Installateur non signé · Téléchargez uniquement sur github.com/erikpuw/puwbar",
    install: "Installer",
    uninstall: "Désinstaller",
    close: "Annuler",
    finish: "Terminer",
    done: "{app} a été installé avec succès !",
    done_task: "{app} installé ! Démarrage immédiat activé (Task Scheduler).",
    done_run_key: "{app} installé ! (UAC refusé, démarrage standard via Registre Run.)",
    removed: "PuwBar a été désinstallé et la barre des tâches native restaurée.",
    still_running: "L’ancien PuwBar est encore ouvert. Quittez PuwBar (Ctrl+Alt+Shift+X) puis réessayez.",
    needs_admin: "Les droits administrateur sont requis pour modifier le dossier {dir}.",
    folder_error: "Problème avec le dossier {dir} : {error}",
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
