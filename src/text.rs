//! The interface's words in its language ([`lang`]): English, Russian,
//! Chinese (Simplified).

use std::sync::OnceLock;

// Some are Windows' and Linux's windows' only, some macOS's.
#[allow(dead_code)]
#[derive(Clone, Copy)]
pub enum Key {
    Title,
    Folder,
    Choose,
    Play,
    ChooseFolder,
    NotTheGame,
    /// `{v}`: the version.
    OtherVersion,
    /// `{v}`: the version.
    Ready,
    Started,
    Games,
    Join,
    Leave,
    Host,
    Start,
    SignIn,
    SigningIn,
    SignedIn,
    SignInFailed,
    SignInFirst,
    SignedInPage,
    SignInFailedPage,
    Joined,
    Say,
    /// `{n}`: seconds.
    StartsIn,
    GameStarting,
    MapDownloading,
    /// The list's state words.
    Lobby,
    Playing,
    Maps,
    /// A free slot taken.
    Take,
    Open,
    Closed,
    /// The tables' columns.
    ColGame,
    ColMap,
    ColHost,
    ColPlayers,
    ColState,
    ColType,
    ColAuthor,
    /// The map types.
    Melee,
    Forces,
    Fixed,
    NoMaps,
    NoMapsFound,
    /// `{n}`: a team's number.
    Team,
    SignInToChat,
    /// The side's menu.
    MenuGames,
    MenuMaps,
    /// The Games page's search, filters, switch.
    SearchMaps,
    Filters,
    HostedOnly,
    /// Sets of tags hidden from the maps: the pull-down, its items, the
    /// line saying them, the dialog.
    HideTags,
    NewSet,
    /// `{set}`.
    ShowAgain,
    /// `{sets}`.
    NotShown,
    HideTagsAbout,
    /// `{tag}`.
    NoSuchTag,
    Ok,
    Cancel,
    Any,
    NothingHosted,
    MenuLobby,
    MenuGame,
    MenuReports,
    MenuSettings,
    /// The Settings page's line under its title.
    SettingsNote,
    /// `{why}`, `{path}`.
    GameStopped,
    ReportEnded,
    /// `{why}`.
    ReportStopped,
    ReportRunning,
    NoReports,
    OpenFolder,
    Copy,
    Copied,
    /// The chat rooms: the site's; `{name}`: a map's, a game's.
    ChatGlobal,
    ChatMap,
    ChatGame,
    NotInGame,
    SignOut,
    NotSignedIn,
    /// Updates: `{m}` this version, `{v}` the new one, `{p}` percents.
    UpdateIdle,
    UpdateAsking,
    UpdateLatest,
    UpdateLoading,
    UpdateReady,
    UpdateOut,
    UpdateFailed,
    UpdateNotTaken,
    UpdateCheck,
    UpdateRestart,
    UpdateGet,
    /// The map page, the lobby's steps said (`{name}`, `{n}`, `{taken}`,
    /// `{all}`, `{got}`, `{p}`, `{why}`).
    QuickPlayAbout,
    HostAbout,
    GamesOfMap,
    NoGamesOfMap,
    Back,
    PlayersN,
    QuickSearching,
    Hosting,
    HostFailed,
    Joining,
    JoinFailed,
    InLobby,
    QuickJoined,
    JoinedOwner,
    MapDownloadingOf,
    MapReady,
    MapThere,
    MapFailed,
    AssetsDownloading,
    AssetsFailed,
    NeedFolder,
    SignInToPlay,
    GameStartingLong,
    WaitingInGame,
    Size,
    Language,
    /// The window's top: what it is; the chat's switch (shown beside the game).
    Header,
    ChatInGame,
    ColorsToSite,
    ColorsToSiteAbout,
    ColorsSent,
    ColorsNotSent,
}

/// The system's language (its first preferred), lowercase: `ru`, `en-us` ...
fn system_language() -> String {
    #[cfg(target_os = "macos")]
    {
        use objc2_foundation::NSLocale;
        if let Some(l) = NSLocale::preferredLanguages().firstObject() {
            return l.to_string().to_lowercase();
        }
    }
    #[cfg(windows)]
    {
        use windows::Win32::Globalization::GetUserDefaultLocaleName;
        let mut b = [0u16; 85];
        let n = unsafe { GetUserDefaultLocaleName(&mut b) };
        if n > 1 {
            return String::from_utf16_lossy(&b[..n as usize - 1]).to_lowercase();
        }
    }
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default().to_lowercase()
}

/// The interface's languages.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lang {
    En,
    Ru,
    Zh,
}

/// The language: `WC3_LAUNCHER_LANG` (en, ru, zh), else the settings'
/// (`[launcher] language`), else the system's: Russian also for Ukrainian
/// and Belarusian, Chinese for any Chinese, else English.
pub fn lang() -> Lang {
    static L: OnceLock<Lang> = OnceLock::new();
    *L.get_or_init(|| {
        let chosen = std::env::var("WC3_LAUNCHER_LANG").ok().filter(|l| !l.is_empty()).or_else(|| crate::Settings::load().language);
        let l = chosen.unwrap_or_else(system_language).to_lowercase();
        if ["ru", "uk", "be"].iter().any(|p| l.starts_with(p)) {
            Lang::Ru
        } else if l.starts_with("zh") {
            Lang::Zh
        } else {
            Lang::En
        }
    })
}

/// Words in the interface's language.
pub fn pick<'a>(en: &'a str, ru: &'a str, zh: &'a str) -> &'a str {
    match lang() {
        Lang::En => en,
        Lang::Ru => ru,
        Lang::Zh => zh,
    }
}

pub fn t(k: Key) -> &'static str {
    let (en, ru, zh) = match k {
        Key::Title => ("Warcraft III", "Warcraft III", "Warcraft III"),
        Key::Folder => ("Game folder:", "Папка игры:", "游戏文件夹："),
        Key::Choose => ("Choose…", "Выбрать…", "选择…"),
        Key::Play => ("Play", "Играть", "开始游戏"),
        Key::ChooseFolder => ("Choose the folder of Warcraft III 1.26a.", "Выберите папку Warcraft III 1.26a.", "请选择 Warcraft III 1.26a 的文件夹。"),
        Key::NotTheGame => ("No Warcraft III here: no Game.dll.", "Здесь нет Warcraft III: нет Game.dll.", "这里没有 Warcraft III：找不到 Game.dll。"),
        Key::OtherVersion => ("Warcraft III {v}: only 1.26a runs.", "Warcraft III {v}: запускается только 1.26a.", "Warcraft III {v}：只能运行 1.26a。"),
        Key::Ready => ("Warcraft III {v}.", "Warcraft III {v}.", "Warcraft III {v}。"),
        Key::Started => ("The game is started.", "Игра запущена.", "游戏已启动。"),
        Key::Games => ("Games on WarRaft:", "Игры на WarRaft:", "WarRaft 上的游戏："),
        Key::Join => ("Join", "Войти", "加入"),
        Key::Leave => ("Leave", "Выйти", "离开"),
        Key::Host => ("Host", "Создать", "创建房间"),
        Key::Start => ("Start", "Начать", "开始"),
        Key::SignIn => ("Sign in…", "Войти на сайт…", "登录网站…"),
        Key::SigningIn => ("Allow the launcher in the browser.", "Разрешите лаунчер в браузере.", "请在浏览器中允许启动器。"),
        Key::SignedIn => ("Signed in.", "Вход выполнен.", "已登录。"),
        Key::SignInFailed => ("Not signed in:", "Вход не удался:", "登录失败："),
        Key::SignInFirst => ("Sign in to host a game.", "Чтобы создать игру, войдите на сайт.", "创建游戏前请先登录网站。"),
        Key::SignedInPage => ("Signed in: back to the launcher.", "Вход выполнен: вернитесь в лаунчер.", "已登录：请回到启动器。"),
        Key::SignInFailedPage => ("Not signed in. Try again from the launcher.", "Вход не удался. Попробуйте ещё раз из лаунчера.", "登录失败。请在启动器中重试。"),
        Key::Joined => ("In the lobby «{name}»: {taken} of {all} players. The game starts when its host presses Start.", "Вы в лобби «{name}»: игроков {taken} из {all}. Игра запустится, когда хозяин нажмёт «Начать».", "您在房间「{name}」中：{taken}/{all} 名玩家。房主点击「开始」后游戏启动。"),
        Key::Say => ("Say", "Сказать", "发送"),
        Key::StartsIn => ("Starts in {n}…", "Начало через {n}…", "{n} 秒后开始…"),
        Key::GameStarting => ("The game is starting.", "Игра запускается.", "游戏正在启动。"),
        Key::MapDownloading => ("Downloading the map…", "Скачивается карта…", "正在下载地图…"),
        Key::Lobby => ("lobby", "лобби", "房间中"),
        Key::Playing => ("playing", "идёт", "进行中"),
        Key::Maps => ("Maps to host:", "Карты для игры:", "可玩的地图："),
        Key::Take => ("Take", "Занять", "占用"),
        Key::Open => ("Open", "Открыт", "空位"),
        Key::Closed => ("Closed", "Закрыт", "关闭"),
        Key::ColGame => ("Game", "Игра", "游戏"),
        Key::ColMap => ("Map", "Карта", "地图"),
        Key::ColHost => ("Host", "Хозяин", "房主"),
        Key::ColPlayers => ("Players", "Игроки", "玩家"),
        Key::ColState => ("State", "Состояние", "状态"),
        Key::ColType => ("Type", "Тип", "类型"),
        Key::ColAuthor => ("Author", "Автор", "作者"),
        Key::Melee => ("Melee", "Мили", "对战"),
        Key::Forces => ("Custom forces", "Свои команды", "自定义队伍"),
        Key::Fixed => ("Fixed settings", "Без выбора", "固定设置"),
        Key::NoMaps => ("No maps on the site.", "На сайте нет карт.", "网站上还没有地图。"),
        Key::NoMapsFound => ("No maps found: change the search or the filters (hidden tags too).", "Карт не найдено: измените поиск или фильтры (и скрытые теги).", "没有找到地图：请修改搜索或筛选条件（包括隐藏的标签）。"),
        Key::Team => ("Team {n}", "Команда {n}", "队伍 {n}"),
        Key::SignInToChat => ("Sign in to chat.", "Чтобы писать в чат, войдите на сайт.", "登录网站后才能聊天。"),
        Key::MenuGames => ("Games", "Игры", "游戏"),
        Key::MenuMaps => ("Maps", "Карты", "地图"),
        Key::SearchMaps => ("Search maps", "Поиск карт", "搜索地图"),
        Key::Filters => ("Filters", "Фильтры", "筛选"),
        Key::HostedOnly => ("Hosted only", "Только хостящиеся", "只看有房间的"),
        Key::HideTags => ("Hide tags", "Скрыть теги", "隐藏标签"),
        Key::NewSet => ("New set…", "Новый набор…", "新建标签组…"),
        Key::ShowAgain => ("Show again: {set}", "Показывать снова: {set}", "重新显示：{set}"),
        Key::NotShown => ("Not shown: {sets}", "Не показываются: {sets}", "不显示：{sets}"),
        Key::HideTagsAbout => ("Maps whose post has all the tags of the set won't be shown. Kept in the launcher.", "Карты, у поста которых есть все теги набора, не будут показываться. Хранится в лаунчере.", "帖子带有该组全部标签的地图将不再显示。此设置保存在启动器中。"),
        Key::NoSuchTag => ("#{tag}: no such tag on the site.", "#{tag}: на сайте нет такого тега.", "#{tag}：网站上没有这个标签。"),
        Key::Ok => ("OK", "OK", "确定"),
        Key::Cancel => ("Cancel", "Отмена", "取消"),
        Key::Any => ("Any", "Любой", "不限"),
        Key::NothingHosted => ("Nothing is hosted now: choose a map, then Play or Host.", "Сейчас ничего не хостится: выберите карту и нажмите «Играть» или «Создать».", "现在没有房间：选择一张地图，点击「开始游戏」或「创建房间」。"),
        Key::MenuLobby => ("Lobby", "Лобби", "房间"),
        Key::MenuGame => ("Warcraft III", "Warcraft III", "Warcraft III"),
        Key::MenuReports => ("Reports", "Отчёты", "报告"),
        Key::MenuSettings => ("Settings", "Настройки", "设置"),
        Key::SettingsNote => ("The game's graphics: the game takes them when it starts.", "Графика игры: применяется при запуске игры.", "游戏画面设置：在游戏启动时生效。"),
        Key::GameStopped => ("The game stopped ({why}). Its report is in Reports: {path}", "Игра остановилась ({why}). Отчёт в «Отчётах»: {path}", "游戏已停止（{why}）。报告在「报告」页：{path}"),
        Key::ReportEnded => ("ended", "завершилась", "已结束"),
        Key::ReportStopped => ("stopped: {why}", "упала: {why}", "已崩溃：{why}"),
        Key::ReportRunning => ("running, or the launcher stopped", "идёт или лаунчер закрыт", "正在运行，或启动器已关闭"),
        Key::NoReports => ("No reports yet: each game's run writes one.", "Отчётов пока нет: каждый запуск игры пишет свой.", "还没有报告：每次运行游戏都会生成一份。"),
        Key::OpenFolder => {
            if cfg!(target_os = "macos") {
                ("Show in Finder", "Показать в Finder", "在访达中显示")
            } else if cfg!(windows) {
                ("Show in Explorer", "Показать в Проводнике", "在资源管理器中显示")
            } else {
                ("Show in Files", "Показать в файлах", "在文件管理器中显示")
            }
        }
        Key::Copy => ("Copy", "Копировать", "复制"),
        Key::Copied => ("The report is copied.", "Отчёт скопирован.", "报告已复制。"),
        Key::ChatGlobal => ("Everyone", "Общий", "公共"),
        Key::ChatMap => ("Map: {name}", "Карта: {name}", "地图：{name}"),
        Key::ChatGame => ("Game: {name}", "Игра: {name}", "游戏：{name}"),
        Key::NotInGame => ("Not in a game: choose a map in Games, then Play, Host or join a game of it.", "Вы не в игре: выберите карту в «Играх» и нажмите «Играть», «Создать» или войдите в чужую игру.", "您不在游戏中：在「游戏」页选择一张地图，开始游戏或加入房间。"),
        Key::SignOut => ("Sign out", "Выйти", "退出登录"),
        Key::NotSignedIn => ("Not signed in", "Вход не выполнен", "未登录"),
        Key::UpdateIdle => ("Version {m}", "Версия {m}", "版本 {m}"),
        Key::UpdateAsking => ("Version {m}: checking for updates…", "Версия {m}: проверяем обновления…", "版本 {m}：正在检查更新…"),
        Key::UpdateLatest => ("Version {m}: the latest", "Версия {m}: последняя", "版本 {m}：已是最新"),
        Key::UpdateLoading => ("Version {m}: downloading {v}, {p}%", "Версия {m}: скачивается {v}, {p}%", "版本 {m}：正在下载 {v}，{p}%"),
        Key::UpdateReady => ("Version {m}: {v} is ready, restart to finish", "Версия {m}: {v} готова, осталось перезапустить", "版本 {m}：{v} 已就绪，重启即可完成"),
        Key::UpdateOut => ("Version {m}: {v} is out", "Версия {m}: вышла {v}", "版本 {m}：{v} 已发布"),
        Key::UpdateFailed => ("Version {m}: not updated: {why}", "Версия {m}: обновить не вышло: {why}", "版本 {m}：更新失败：{why}"),
        Key::UpdateNotTaken => ("{v} didn't install last time", "{v} в прошлый раз не установилась", "{v} 上次没有安装成功"),
        Key::UpdateCheck => ("Check for updates", "Проверить обновления", "检查更新"),
        Key::UpdateRestart => ("Restart", "Перезапустить", "重启"),
        Key::QuickPlayAbout => ("Joins a lobby of this map that has free slots (or opens one): the game starts by itself as soon as all {n} players are in.", "Вы попадёте в лобби этой карты со свободными местами (или в новое): игра начнётся сама, как только наберутся все {n} игроков.", "加入这张地图有空位的房间（没有就新建一个）：{n} 名玩家到齐后游戏自动开始。"),
        Key::HostAbout => ("Your own lobby: you choose who plays and when to start, computers too.", "Своё лобби: вы решаете, кто играет и когда начать, можно добавить компьютеров.", "您自己的房间：由您决定谁参加、何时开始，也可以加入电脑玩家。"),
        Key::GamesOfMap => ("Games of this map: {n}", "Игры этой карты: {n}", "这张地图的房间：{n}"),
        Key::NoGamesOfMap => ("Nobody hosts this map now: Play opens a lobby others will join.", "Эту карту сейчас никто не хостит: «Играть» откроет лобби, в которое зайдут другие.", "现在没有人为这张地图开房间：点击「开始游戏」会新建一个房间，其他人可以加入。"),
        Key::Back => ("‹ All maps", "‹ Все карты", "‹ 全部地图"),
        Key::PlayersN => ("{n} players", "игроков: {n}", "{n} 名玩家"),
        Key::QuickSearching => ("Looking for a lobby of this map with free slots…", "Ищем лобби этой карты со свободными местами…", "正在寻找这张地图有空位的房间…"),
        Key::Hosting => ("Opening your lobby on WarRaft…", "Создаём ваше лобби на WarRaft…", "正在 WarRaft 上创建您的房间…"),
        Key::HostFailed => ("The lobby didn't open: {why}", "Лобби не создалось: {why}", "房间创建失败：{why}"),
        Key::Joining => ("Joining the lobby…", "Входим в лобби…", "正在进入房间…"),
        Key::JoinFailed => ("Couldn't join: {why}", "Войти не получилось: {why}", "无法加入：{why}"),
        Key::InLobby => ("In the lobby: getting the map ready…", "Вы в лобби: готовим карту…", "已进入房间：正在准备地图…"),
        Key::QuickJoined => ("In the lobby «{name}»: {taken} of {all} players. The game starts by itself when all are in.", "Вы в лобби «{name}»: игроков {taken} из {all}. Игра начнётся сама, когда наберутся все.", "您在房间「{name}」中：{taken}/{all} 名玩家。人满后游戏自动开始。"),
        Key::JoinedOwner => ("Your lobby «{name}»: {taken} of {all} players. Press Start when you're ready.", "Ваше лобби «{name}»: игроков {taken} из {all}. Нажмите «Начать», когда будете готовы.", "您的房间「{name}」：{taken}/{all} 名玩家。准备好后点击「开始」。"),
        Key::MapDownloadingOf => ("Downloading the map «{name}»: {got} of {all} MB ({p}%)", "Скачиваем карту «{name}»: {got} из {all} МБ ({p}%)", "正在下载地图「{name}」：{got} / {all} MB（{p}%）"),
        Key::MapReady => ("The map «{name}» is downloaded.", "Карта «{name}» скачана.", "地图「{name}」已下载。"),
        Key::MapThere => ("The map «{name}» is already in the game's folder.", "Карта «{name}» уже есть в папке игры.", "地图「{name}」已在游戏文件夹中。"),
        Key::MapFailed => ("The map didn't download: {why}", "Карта не скачалась: {why}", "地图下载失败：{why}"),
        Key::AssetsDownloading => ("Downloading the map's models and textures: {n} of {all} ({got} MB)", "Скачиваем модели и текстуры карты: {n} из {all} ({got} МБ)", "正在下载地图的模型和贴图：{n} / {all}（{got} MB）"),
        Key::AssetsFailed => ("Some of the map's models didn't download ({why}): tried again as the game loads", "Часть моделей карты не скачалась ({why}): попробуем ещё раз при загрузке игры", "部分地图模型下载失败（{why}）：游戏加载时会重试"),
        Key::NeedFolder => ("Choose the game's folder first: the Warcraft III page.", "Сначала выберите папку игры: страница «Warcraft III».", "请先选择游戏文件夹：「Warcraft III」页。"),
        Key::SignInToPlay => ("Sign in to play: the button at the top left.", "Чтобы играть, войдите на сайт: кнопка слева вверху.", "登录网站后才能游戏：左上角的按钮。"),
        Key::GameStartingLong => ("Warcraft III is starting: it joins the game by itself, nothing to press. The first start takes longer.", "Запускается Warcraft III: он сам войдёт в игру, ничего нажимать не нужно. Первый запуск дольше.", "Warcraft III 正在启动：它会自动加入游戏，无需任何操作。第一次启动较慢。"),
        Key::WaitingInGame => ("Waiting for the other players' games to connect…\nThe game starts when everyone is in (a minute at most).", "Ждём, пока игры остальных игроков подключатся…\nИгра начнётся, когда войдут все (не дольше минуты).", "正在等待其他玩家的游戏连接…\n所有人到齐后游戏开始（最多一分钟）。"),
        Key::Size => ("{n} MB", "{n} МБ", "{n} MB"),
        Key::Header => ("WarRaft — Warcraft III launcher", "WarRaft — лаунчер Warcraft III", "WarRaft — Warcraft III 启动器"),
        Key::ColorsToSite => ("The launcher's colours on the site", "Цвета лаунчера на сайте", "在网站上使用启动器的颜色"),
        Key::ColorsToSiteAbout => ("The system's theme the launcher is in (its background, its accent) becomes your theme on warraft.org, kept with your account; sent again when it changes. Signed in only.", "Системная тема, в которой лаунчер (её фон и акцент), становится вашей темой на warraft.org и хранится в аккаунте; отправляется заново, когда меняется. Только когда вы вошли.", "启动器所用的系统主题（背景和强调色）会成为你在 warraft.org 上的主题并保存在账号中；主题变化时会重新发送。仅在登录后。"),
        Key::ColorsSent => ("The launcher's colours are now your theme on the site.", "Цвета лаунчера теперь ваша тема на сайте.", "启动器的颜色现已成为你在网站上的主题。"),
        Key::ColorsNotSent => ("The colours didn't reach the site: {why}", "Цвета не дошли до сайта: {why}", "颜色未能发送到网站：{why}"),
        Key::ChatInGame => ("Show in the game", "Показывать во время игры", "游戏中显示"),
        Key::Language => ("Language", "Язык", "语言"),
        Key::UpdateGet => ("Download", "Скачать", "下载"),
    };
    pick(en, ru, zh)
}

/// A player colour's name (0 red .. 11 brown).
pub fn color_name(c: u8) -> &'static str {
    const EN: [&str; 12] = ["Red", "Blue", "Teal", "Purple", "Yellow", "Orange", "Green", "Pink", "Gray", "Light Blue", "Dark Green", "Brown"];
    const RU: [&str; 12] = ["Красный", "Синий", "Бирюзовый", "Фиолетовый", "Жёлтый", "Оранжевый", "Зелёный", "Розовый", "Серый", "Голубой", "Тёмно-зелёный", "Коричневый"];
    const ZH: [&str; 12] = ["红色", "蓝色", "青色", "紫色", "黄色", "橙色", "绿色", "粉色", "灰色", "浅蓝色", "深绿色", "棕色"];
    let i = (c as usize).min(11);
    pick(EN[i], RU[i], ZH[i])
}

/// The player colours as the game draws them (RGB).
pub const COLORS: [(u8, u8, u8); 12] =
    [(255, 3, 3), (0, 66, 255), (28, 230, 185), (84, 0, 129), (255, 252, 1), (254, 138, 14), (32, 192, 0), (229, 91, 176), (149, 150, 151), (126, 191, 241), (16, 98, 70), (78, 42, 4)];

/// The races a player chooses from (the site's names) and theirs here.
pub const RACES: [&str; 5] = ["human", "orc", "undead", "nightelf", "random"];

pub fn race_name(r: &str) -> &'static str {
    let (en, ru, zh) = match r {
        "human" => ("Human", "Люди", "人类"),
        "orc" => ("Orc", "Орда", "兽人"),
        "undead" => ("Undead", "Нежить", "不死族"),
        "nightelf" => ("Night Elf", "Ночные эльфы", "暗夜精灵"),
        _ => ("Random", "Случайная", "随机"),
    };
    pick(en, ru, zh)
}

/// A computer of a level (0 easy, 1 normal, 2 insane).
pub fn computer_name(ai: u8) -> &'static str {
    let (en, ru, zh) = match ai {
        0 => ("Computer (Easy)", "Компьютер (лёгкий)", "电脑（简单）"),
        2 => ("Computer (Insane)", "Компьютер (сильный)", "电脑（疯狂）"),
        _ => ("Computer (Normal)", "Компьютер (обычный)", "电脑（普通）"),
    };
    pick(en, ru, zh)
}

/// A map's layout (melee, forces, fixed) in words.
pub fn layout_name(l: &str) -> &'static str {
    t(match l {
        "melee" => Key::Melee,
        "fixed" => Key::Fixed,
        _ => Key::Forces,
    })
}
