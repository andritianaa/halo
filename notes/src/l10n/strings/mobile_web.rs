//! 手机与网页: the Chinese key, then 繁體中文, 日本語, 한국어, Français, Español, العربية, Türkçe, Tiếng Việt
//! ("" where there is none yet: English shows). `python3 tools/l10n/keys.py --missing ja` lists what is left.
pub(super) const STRINGS: &[super::Row] = &[
    ("取消置顶", ["取消釘選", "ピン留めを外す", "고정 해제", "Désépingler", "Dejar de fijar", "إلغاء التثبيت", "Sabitlemeyi Kaldır", "Bỏ ghim"]),
    ("内部存储 › Documents › Halo notes", ["內部儲存空間 › Documents › Halo notes", "内部ストレージ › Documents › Halo notes", "내부 저장소 › Documents › Halo notes", "Stockage interne › Documents › Halo notes", "Almacenamiento interno › Documents › Halo notes", "وحدة التخزين الداخلية › Documents › Halo notes", "Dahili depolama › Documents › Halo notes", "Bộ nhớ trong › Documents › Halo notes"]),
    ("「文件」› Halo notes", ["「檔案」› Halo notes", "「ファイル」› Halo notes", "파일 › Halo notes", "Fichiers › Halo notes", "Archivos › Halo notes", "الملفات › Halo notes", "Dosyalar › Halo notes", "Tệp › Halo notes"]),
];
