//! 设计系统与通用控件: the Chinese key, then 繁體中文, 日本語, 한국어, Français, Español, العربية, Türkçe, Tiếng Việt
//! ("" where there is none yet: English shows). `python3 tools/l10n/keys.py --missing ja` lists what is left.
pub(super) const STRINGS: &[super::Row] = &[
    ("Craft for macOS 的文档样式：SF Pro 15 / 22，虚点分隔线，蓝色强调。", ["Craft for macOS 的文件樣式：SF Pro 15 / 22、虛點分隔線、藍色強調。", "Craft for macOS のドキュメントスタイル：SF Pro 15 / 22、点線の区切り線、青のアクセント。", "Craft for macOS의 문서 스타일: SF Pro 15 / 22, 점선 구분선, 파란색 강조.", "Style de document Craft pour macOS : SF Pro 15 / 22, séparateurs pointillés et accents bleus.", "Estilo de documento de Craft para macOS: SF Pro 15 / 22, separadores punteados y acentos azules.", "تنسيق على طراز Craft: ‏SF Pro 15 / 22، وفواصل منقّطة، ولمسات زرقاء.", "macOS için Craft belge stili: SF Pro 15 / 22, noktalı ayırıcılar ve mavi vurgular.", "Kiểu chữ tài liệu của Craft cho macOS: SF Pro 15 / 22, đường phân cách chấm, điểm nhấn xanh dương."]),
    ("正文 16 / 26，标题 Medium，蓝色链接。", ["內文 16 / 26、標題 Medium、藍色連結。", "本文 16 / 26、見出しは Medium、青いリンク。", "본문 16 / 26, 제목 Medium, 파란색 링크.", "Texte 16 / 26, titres Medium et liens bleus.", "Texto 16 / 26, títulos Medium y enlaces azules.", "نص 16 / 26، وعناوين متوسطة السماكة، وروابط زرقاء.", "Metin 16 / 26, Medium başlıklar ve mavi bağlantılar.", "Nội dung 16 / 26, tiêu đề Medium, liên kết xanh dương."]),
    ("几秒前", ["幾秒前", "数秒前", "몇 초 전", "il y a quelques secondes", "hace unos segundos", "قبل بضع ثوانٍ", "birkaç saniye önce", "vài giây trước"]),
    ("前天", ["前天", "一昨日", "그저께", "Avant-hier", "Anteayer", "قبل يومين", "Evvelsi gün", "hôm kia"]),
    ("基础样式不使用", ["基礎樣式未使用", "基本スタイルでは未使用", "기본 스타일에서는 쓰지 않음", "non utilisé par le style de base", "no se usa en el estilo base", "غير مستخدم في النمط الأساسي", "temel stil tarafından kullanılmaz", "Kiểu cơ bản không dùng"]),
    ("还原", ["還原", "元に戻す（縮小）", "이전 크기로 복원", "Restaurer", "Restaurar", "استعادة", "Geri yükle", "Khôi phục"]),
    ("最大化", ["最大化", "最大化", "최대화", "Agrandir", "Maximizar", "تكبير", "Ekranı kapla", "Phóng to tối đa"]),
    ("今天 {h:02}:{mi:02}", ["今天 {h:02}:{mi:02}", "今日 {h:02}:{mi:02}", "오늘 {h:02}:{mi:02}", "Aujourd’hui {h:02}:{mi:02}", "Hoy {h:02}:{mi:02}", "اليوم {h:02}:{mi:02}", "Bugün {h:02}:{mi:02}", "Hôm nay {h:02}:{mi:02}"]),
    ("昨天 {h:02}:{mi:02}", ["昨天 {h:02}:{mi:02}", "昨日 {h:02}:{mi:02}", "어제 {h:02}:{mi:02}", "Hier {h:02}:{mi:02}", "Ayer {h:02}:{mi:02}", "أمس {h:02}:{mi:02}", "Dün {h:02}:{mi:02}", "Hôm qua {h:02}:{mi:02}"]),
    ("{mo}月{d}日 {h:02}:{mi:02}", ["{mo}月{d}日 {h:02}:{mi:02}", "{mo}月{d}日 {h:02}:{mi:02}", "{mo}월 {d}일 {h:02}:{mi:02}", "{d}/{mo} {h:02}:{mi:02}", "{d}/{mo} {h:02}:{mi:02}", "{d}/{mo} {h:02}:{mi:02}", "{d}.{mo} {h:02}:{mi:02}", "{d}/{mo} {h}:{mi}"]),
    ("等宽", ["等寬", "等幅", "고정폭", "Chasse fixe", "Monoespaciada", "ثابت العرض", "Eş aralıklı", "Đơn cách"]),
    ("楷体·手写", ["楷體·手寫", "楷書・手書き", "해서·손글씨", "Kai et manuscrites", "Kai y manuscritas", "كاي وخط يدوي", "Kai ve el yazısı", "Khải thư · viết tay"]),
    ("圆体", ["圓體", "丸ゴシック", "둥근 글꼴", "Arrondies", "Redondeadas", "مستديرة", "Yuvarlak", "Bo tròn"]),
    ("西文衬线", ["西文襯線", "欧文セリフ", "라틴 세리프", "Avec empattements", "Con serifa", "بزوائد", "Tırnaklı", "Có chân (Latin)"]),
    ("西文无衬线", ["西文無襯線", "欧文サンセリフ", "라틴 산세리프", "Sans empattement", "Sin serifa", "بلا زوائد", "Tırnaksız", "Không chân (Latin)"]),
    ("深色效果由浅色配色推算，主题不能单独写深色值", ["深色效果由淺色配色推算，主題無法另外指定深色值", "ダークの配色はライトの配色から算出されます。テーマでダーク用の値は指定できません", "다크 색상은 라이트 색상에서 계산되며, 테마에서 따로 지정할 수 없습니다", "l’apparence sombre est calculée à partir des couleurs claires ; un thème ne peut pas définir la sienne", "el aspecto oscuro se calcula a partir de los colores claros; un tema no puede definir el suyo", "المظهر الداكن يُحسب من الألوان الفاتحة؛ لا يمكن للسمة تحديد ألوانها الداكنة", "koyu görünüm açık renklerden hesaplanır; tema kendi koyu değerlerini belirleyemez", "hiệu ứng tối được suy ra từ bảng màu sáng; chủ đề không thể tự đặt giá trị màu tối riêng"]),
    ("经典", ["經典", "クラシック", "클래식", "Classique", "Clásico", "كلاسيكي", "Klasik", "Cổ điển"]),
];
