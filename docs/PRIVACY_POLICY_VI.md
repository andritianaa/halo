# Chính sách quyền riêng tư của Halo

**Áp dụng cho:** Halo 1.0.2 và Halo notes, ứng dụng ghi chú được cài cùng
**Liên hệ:** [github.com/andritianaa/halo/issues](https://github.com/andritianaa/halo/issues) (công khai: đừng bao giờ đăng mật khẩu hay tệp riêng tư ở đó)

[English](PRIVACY_POLICY.md)

## Tóm tắt

- Halo không có tài khoản, quảng cáo, phân tích hay thống kê sử dụng. Khi gặp sự cố, Halo gửi một báo cáo nhỏ, trừ khi bạn tắt: xem phần Báo cáo sự cố.
- Dữ liệu của bạn nằm trong các tệp trên máy của bạn.
- Một số tính năng hỏi dịch vụ trực tuyến. Tất cả được liệt kê bên dưới, kèm dữ liệu được gửi. **Chế độ hoàn toàn ngoại tuyến** (Bảo mật, mục Quyền riêng tư) dừng tất cả trong Halo cùng lúc, trừ phép thử kết nối tới bộ định tuyến của bạn.
- Mã nguồn công khai nên bạn có thể tự kiểm tra: [github.com/andritianaa/halo](https://github.com/andritianaa/halo).

Mọi dịch vụ được truy cập qua Internet đều thấy địa chỉ IP của bạn, như với bất kỳ trang web nào. Các dịch vụ bên dưới do bên khác vận hành, theo chính sách riêng của họ.

## Dữ liệu Halo gửi đi

| Tính năng | Ban đầu | Dữ liệu được gửi | Gửi tới |
| --- | --- | --- | --- |
| Cập nhật | Bật | Không có gì về bạn: tên chương trình và một yêu cầu web thông thường | `halo.araylab.com`, hoặc GitHub nếu trang không phản hồi |
| Ảnh bìa | Bật | Tên bài và nghệ sĩ đang phát, hoặc liên kết của nó | YouTube, SoundCloud, máy chủ ảnh của Spotify |
| Lời bài hát | Bật | Tên bài, nghệ sĩ, album và thời lượng | Các dịch vụ lời bài hát bên dưới |
| Phụ đề | Bật | Mã của video YouTube | YouTube |
| Video nền (Spotify Canvas) | Bật | Tên bài và nghệ sĩ, sau đó là liên kết Spotify của bài | Spotify, Musixmatch, `canvasdownloader.com` |
| Thời tiết | Tắt | Địa chỉ IP để tìm thành phố, hoặc thành phố bạn nhập, sau đó là tọa độ | `ipwho.is`, Open-Meteo |
| AI trong thanh tìm kiếm | Cần khóa của bạn | Tin nhắn, đoạn hội thoại gần đây và khóa của bạn | Nhà cung cấp bạn chọn |
| Danh sách mô hình AI, thử khóa | Khi đã có khóa, sau đó mỗi ngày một lần; phép thử khi bạn bấm | Khóa của bạn, và một từ khi thử | Nhà cung cấp của khóa đó |
| Gói thuê bao AI | Tắt | Yêu cầu do chương trình Codex của bạn thực hiện | OpenAI |
| Đổi tiền tệ | Khi bạn yêu cầu | Hai mã tiền tệ, không gửi số tiền | `api.frankfurter.dev` |
| Mô hình dịch | Khi bạn tải về | Yêu cầu tải thông thường, không bao giờ gửi văn bản của bạn | Hugging Face, và NuGet cho card đồ họa |
| Menu Mạng | Khi bạn mở | Phép thử kết nối | Bộ định tuyến của bạn và `1.1.1.1` (Cloudflare) |
| Sao chép IP công khai | Khi bạn yêu cầu | Một yêu cầu web thông thường | `api.ipify.org` |
| Thả ảnh từ một trang web | Khi bạn làm vậy | Yêu cầu tải thông thường | Trang chứa ảnh |

**Lời bài hát.** Halo có thể hỏi nhiều dịch vụ cho cùng một bài: BetterLyrics (`lyrics-api.boidu.dev`), BiniLyrics (`lyrics-api.binimum.org`), PaxSenix, LyricsPlus, SimpMusic, Unison, KuGou, LRCLIB, Musixmatch, Genius, Qobuzify, Megalobiz, YouTube Music và Apple (`itunes.apple.com`).

**Video nền.** Tính năng này đang thử nghiệm và ban đầu được bật. Nó không cần tài khoản Spotify và chưa được Spotify chấp thuận. Bạn có thể tắt trong trang Quyền riêng tư.

**Cập nhật.** Thỉnh thoảng Halo đọc `https://halo.araylab.com/updates/releases.json`. Ban đầu, Halo cũng tự tải và cài phiên bản mới khi bạn không dùng máy. Halo chỉ cài tệp có chữ ký, kích thước và mã băm đúng. Cả hai công tắc nằm trong Ứng dụng, mục Cập nhật.

**AI.** Mở thanh tìm kiếm hoặc gõ chữ không gửi gì cả. Tin nhắn chỉ rời khỏi máy khi bạn gửi, đi thẳng tới nhà cung cấp, không qua máy chủ nào của chúng tôi. Mỗi khóa chỉ được gửi tới đúng nhà cung cấp của nó: OpenRouter, OpenAI, Anthropic, DeepSeek, Google Gemini, Mistral, Groq, xAI, Together, Fireworks, Perplexity hoặc Cohere. Bạn cũng có thể dùng Ollama hoặc LM Studio chạy trên máy của bạn, hoặc một máy chủ ở địa chỉ bạn nhập. Với các nhà cung cấp bạn đã thiết lập, Halo hỏi danh sách mô hình mỗi ngày một lần, hoặc khi bạn bấm. Dữ liệu mà nhà cung cấp giữ lại phụ thuộc vào quy định của họ và tài khoản của bạn.

## Dữ liệu ở lại trên máy

- **Nội dung đang phát.** Halo đọc bài hát từ Windows. Để nhận ra trang web, Halo đọc tiêu đề cửa sổ và địa chỉ của thẻ phát media trong trình duyệt. Bạn có thể tắt việc đọc địa chỉ trong trang Quyền riêng tư.
- **Tìm kiếm.** Ứng dụng, tệp và phép tính được tìm trên máy. Halo nhớ những gì bạn hay mở để hiển thị trước.
- **Khay clipboard.** Notch giữ lại những gì bạn sao chép, ban đầu trong 30 ngày. Bạn có thể tắt riêng văn bản, ảnh hoặc tệp và đổi thời hạn. Halo bỏ qua nội dung được ứng dụng đánh dấu riêng tư, như trình quản lý mật khẩu, nhưng không thể nhận ra mọi bí mật.
- **Lịch sử clipboard.** Công cụ riêng này ban đầu tắt. Nó có thể được mã hóa cho tài khoản Windows của bạn.
- **Hoạt động.** Ban đầu tắt. Công cụ ghi lại ứng dụng nào ở phía trước và trong bao lâu. Nó không bao giờ ghi những gì bạn gõ. Tiêu đề cửa sổ không được ghi trừ khi bạn yêu cầu.
- **Quick Accent.** Để gợi ý dấu, Halo theo dõi phím bạn giữ. Halo không lưu và không gửi gì.
- **Dịch.** Văn bản được dịch trên máy.
- **Màn hình.** Hiệu ứng kính đọc phần màn hình phía sau notch rồi bỏ ngay. Ảnh chụp, video và bản ghi âm chỉ được tạo khi bạn yêu cầu và lưu trong thư mục bạn chọn.
- **Camera.** Thẻ camera hiển thị hình khi đang mở. Không có gì được ghi lại.
- **Két an toàn.** Tệp và tên tệp được mã hóa bằng mật khẩu của bạn. Không ai mở được két nếu không có mật khẩu hoặc khóa khôi phục, kể cả chúng tôi.
- **Mạng và Wi-Fi.** Ban đầu tắt. Lượng dữ liệu lấy từ bộ đếm của Windows, mật khẩu Wi-Fi được đọc khi bạn mở trang. Không thứ nào được gửi đi.
- **Gói thuê bao AI.** Với Claude Code, Halo thêm một dòng vào cài đặt của nó khi bạn yêu cầu và chỉ lưu phần trăm và thời gian. Xem [giới hạn tài khoản AI](AI_ACCOUNT_USAGE.md).

## Vị trí các tệp

| Thư mục | Nội dung |
| --- | --- |
| `%LOCALAPPDATA%\HaloNotch` | Cài đặt của notch, khay clipboard, hội thoại AI, mô hình dịch |
| `%APPDATA%\HaloNotch` | Nhật ký chẩn đoán và sự cố, trong `logs` |
| `%APPDATA%\Halo` | Cài đặt công cụ, khóa AI (`ai.json`, Halo notes cũng đọc) và danh sách mô hình (`ai-models.json`), công việc, hoạt động, lịch sử clipboard, quy tắc mạng, két an toàn |
| `Documents\Halo notes` | Ghi chú của bạn, trừ khi bạn chọn thư mục khác |
| `%LOCALAPPDATA%\halo-note` | Cài đặt, phông chữ đã tải và nhật ký của Halo notes |

Khóa AI và hội thoại AI được Windows mã hóa cho tài khoản của bạn (DPAPI). Điều này bảo vệ tệp, không bảo vệ phiên đang mở hay máy có phần mềm độc hại.

**Nhật ký.** Halo ghi nhật ký chẩn đoán trên máy. Nhật ký có thể chứa tên bài hát và tiêu đề cửa sổ. Nó không bao giờ được gửi đi. Bạn có thể tắt hoặc xóa trong trang Quyền riêng tư, và hãy đọc lại trước khi đính kèm vào một issue.

## Xóa dữ liệu

Clipboard, lịch sử hoạt động, lịch sử tìm kiếm, hội thoại AI và nhật ký đều có thể xóa trong cài đặt. Gỡ cài đặt Halo sẽ giữ lại dữ liệu của bạn, trừ khi bạn đánh dấu ô để xóa cả ba thư mục đầu tiên ở trên, **kể cả két an toàn**. Ghi chú và thư mục của Halo notes luôn được giữ lại: nếu muốn xóa hết, hãy tự xóa chúng.

Xóa dữ liệu ở đây không xóa những gì một dịch vụ đã nhận. Hãy liên hệ dịch vụ đó.

## Báo cáo sự cố

Khi Halo hoặc Halo notes gặp sự cố, một báo cáo nhỏ được ghi trên máy bạn (`%APPDATA%\Halo\crashes`). Ở lần khởi động sau, báo cáo được gửi tới `halo.araylab.com`, máy chủ của chúng tôi. Tính năng này bật sẵn. Bạn có thể tắt trong Bảo mật, trang Quyền riêng tư, hoặc trong cài đặt của Halo notes: một lựa chọn dùng chung cho cả hai. Chế độ hoàn toàn ngoại tuyến cũng chặn nó.

Báo cáo gồm: ứng dụng nào gặp sự cố, phiên bản, phiên bản Windows, thời điểm và ứng dụng đã chạy bao lâu, vị trí trong mã, thông báo lỗi kỹ thuật đã bỏ phần trong dấu ngoặc kép, đường dẫn, số dài và chữ có dấu; với Halo notes, thêm vài loại thao tác gần nhất, không bao giờ kèm nội dung.

Báo cáo không bao giờ chứa ghi chú, tệp, tên tệp, tên người dùng hay số nhận dạng máy của bạn. Máy chủ không ghi địa chỉ IP kèm báo cáo và xóa báo cáo sau 90 ngày. Nếu Windows đã ghi lại sự cố của Halo hoặc Halo notes, chỉ vị trí và mã lỗi được đọc từ báo cáo đó.

## Halo notes

Halo notes hoạt động không cần kết nối và không cần tài khoản. Nó không gửi số lần sử dụng và không tự kiểm tra cập nhật.

Halo notes kết nối mạng trong các trường hợp sau:

- **Ảnh từ web.** Ghi chú hiển thị ảnh của một trang sẽ tải ảnh từ trang đó. Bạn có thể tắt trong cài đặt của Halo notes, mục mạng và quyền riêng tư.
- **Phông chữ.** Chọn một số phông, hoặc viết tiếng Trung, Nhật, Hàn trên bảng vẽ, sẽ tải phông từ `halo.araylab.com`.
- **AI.** Halo notes dùng nhà cung cấp và khóa đã thiết lập trong Halo. Khi bạn bấm một thao tác hoặc gửi yêu cầu trong bảng AI, văn bản đã chọn, hoặc toàn bộ ghi chú nếu không chọn gì, đi thẳng tới nhà cung cấp đó cùng yêu cầu của bạn. Bảng AI ghi tên nhà cung cấp. Hình ảnh, tệp và đường dẫn của chúng không được gửi. Trước đó không có gì được gửi.
- **Liên kết, nội dung nhúng và nhập dữ liệu.** Mở liên kết, hiển thị trang nhúng hoặc nhập từ dịch vụ trực tuyến sẽ kết nối tới trang đó.

Chế độ hoàn toàn ngoại tuyến áp dụng cho Halo và AI của Halo notes, không áp dụng cho phần còn lại của Halo notes.

## Trang web

halo.araylab.com không có công cụ phân tích và không tải gì từ trang khác. Trang lưu lựa chọn ngôn ngữ của bạn trong cookie. Máy chủ giữ nhật ký truy cập thông thường: địa chỉ IP, ngày giờ, trang và trình duyệt.

## Thay đổi

Mọi thay đổi của chính sách này được công bố trong [kho mã nguồn](https://github.com/andritianaa/halo), nơi bạn có thể so sánh các phiên bản.
