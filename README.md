# Minimal Color Picker

Windows 10/11 x64 için Rust ve Win32 ile yazılmış ekran renk seçici. [deminimis/MinimalColorPicker](https://github.com/deminimis/MinimalColorPicker) projesinin Rust sürümüdür. GPLv3 lisanslıdır.

## Kurulum

`MinimalColorPicker-Setup-x64.exe` dosyasını çalıştırın. İsterseniz kurulumda **Windows ile başlat** seçeneğini işaretleyin. Uygulama açılışta bildirim alanında bekler.

Eski sürümü kullanıyorsanız önce onun tepsi menüsünden çıkın. Yeni sürümde **Windows ile başlat** seçeneğini etkinleştirmek eski sürümün başlangıç kaydını günceller.

## Kullanım

| İşlem | Kontrol |
| --- | --- |
| Renk seçimini başlat | Ctrl + Shift + D veya tepsi simgesine sol tık |
| İmleci 1 fiziksel piksel kaydır | Seçim sırasında yön tuşları |
| HEX kodunu kopyala | Sol tık veya Enter |
| İptal et | Esc veya sağ tık |
| Ayarları aç | Tepsi simgesine sağ tık |

Ön plandaki uygulama monitörün tamamını kaplıyorsa kısayol renk seçiciyi açmaz. Normal pencereye dönünce tekrar çalışır. Bu kontrol yalnızca kısayola basıldığında yapılır.

Büyütecin altındaki şerit kopyalanacak rengi gösterir. HEX kodu ve örnek boyutu, zemin rengine göre siyah veya beyaz görünür.

**Kısayol ata** seçeneğini açıp Ctrl, Alt veya Shift tuşlarından en az biriyle birlikte bir harfe, rakama veya işlev tuşuna basın. Windows bazı kombinasyonları ayırır. Kullanılamayan bir kombinasyon seçerseniz önceki kısayol korunur.

**Örnek boyutu** menüsünde tek pikseli veya 3×3, 5×5 ve 15×15 alanların ortalamasını seçebilirsiniz. Ayarlar `%LOCALAPPDATA%\MinimalColorPicker\settings.txt` dosyasına kaydedilir.

## Derleme

Windows x64 üzerinde Rust stable, Python 3 ve Inno Setup 6 kullanın. Python yalnızca EXE simgesini ekler.

```powershell
cargo test --locked
cargo build --release --locked
python icon.py
ISCC.exe setup.iss
```

Kurulum dosyası `target\MinimalColorPicker-Setup-x64.exe` yolunda oluşturulur.
