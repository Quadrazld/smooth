# iPhone Kestirmeler ile telefondan kumanda

Adımlar İngilizce Shortcuts arayüzüne göredir. Telefon ve bilgisayar aynı ev ağında olmalı.

**Denenenler:** oynat/duraklat, sonraki şarkı, anahtar ve kilit koruması gerçek bir iPhone ile denendi. Ses komutları, “PC'de çal” ve “Telefonda aç” gerçek telefonla henüz denenmedi. Android için bir tarif yok.

## Bilgisayarda

1. Ayarlar > Telefon > **Kestirmelerle kumanda**'yı aç. Güvenlik duvarı sorarsa yalnızca ev ağın için izin ver.
2. Orada yazan adresi (`http://…:26550/v1`) ve anahtarı telefona geçir. Anahtarı kimseyle paylaşma, modemde port açma.

Adres değişirse kestirmedeki adresi de değiştirmek gerekir.

## Ana kestirme: Pc

Sırayla ekle:

1. **Text**: yalnızca anahtar.
2. **Format Date**: `Current Date`, biçim **ISO 8601**, **Include ISO 8601 Time** açık.
3. **Text**: `[1. Text]|[Formatted Date]|[Shortcut Input]|` (sondaki çizgi de yazılır, boşluk yok)
4. **Generate Hash**: 3. adımın yazısı, **SHA256**.
5. **Text**: `[1. Text]|[Hash]`
6. **Generate Hash**: 5. adımın yazısı, **SHA256**.
7. **Get Contents of URL**: bilgisayardaki adres, Method **POST**, Request Body **JSON**, üç **Text** alanı:
   - `t`: 2. adımın tarihi
   - `c`: `Shortcut Input`
   - `s`: 6. adımın sonucu
8. **Get Dictionary Value**: `err`, 7. adımın sonucundan (yalnızca hata olunca doludur, Smooth 1.4.4 ve sonrası).
9. **If** `Dictionary Value` **has any value**: içine **Show Notification** (`Dictionary Value`), **Otherwise** içine **Vibrate Device**.
10. **Stop and Output**: 7. adımın sonucu (yalnızca “Telefonda aç” için gerekir).

## Düğmeler

Her düğme iki kutudur: komutun yazdığı bir **Text** ve **Run Shortcut** (Pc, Input: o Text). Birini yapıp **Duplicate** ile çoğalt.

| Düğme | Komut |
| --- | --- |
| Oynat/Duraklat | `toggle` (ayrı ayrı: `play`, `pause`) |
| Sonraki, Önceki | `next`, `prev` |
| Sesi artır, azalt, kapat | `up`, `down`, `mute` |
| Belirli bir ses | `volume 40` |
| PC'de çal | `song [Shortcut Input]`, kestirmede **Show in Share Sheet** açık |
| Telefonda aç | `status`, sonra **Get Dictionary Value** `url` ve **Open URLs** |

`mute` yalnızca müzik uygulamasını susturur, ikinci kez basınca açar. `up`, `down` ve `volume` da yalnızca onun sesini değiştirir, bilgisayarın genel sesi aynı kalır. Listeden seçmek için `Sustur` ve `%25` gibi satırlar da komut sayılır.

“PC'de çal” YouTube Music bağlantısını Aeri'ye, Spotify ve Apple Music bağlantısını kendi uygulamasına verir. Tarayıcı açılmaz.

## Bildirimler birikmesin

İş olunca telefon yalnızca titrer, yazılı bildirim ancak hata olunca gelir. iPhone'un bildirim ayarlarında Shortcuts genellikle çıkmaz.
