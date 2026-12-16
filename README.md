# Matr

تأثير مطر خفيف لسطح المكتب، مبني بلغة Rust لنظام Windows وmacOS وLinux.

## الاستخدام

شغّل Matr ثم افتح أيقونته بجانب الساعة أو في شريط القوائم على الماك.

- **نمط المطر** يتيح اختيار المطر الكارتوني أو الواقعي.
- **خيارات الصوت** تتيح الصمت أو المطر أو تسجيل مطر ورعد ميداني.
- **إيقاف مؤقت** يوقف المطر والصوت حتى الاستئناف.
- **إغلاق Matr نهائيًا** ينهي التطبيق.

تظهر طبقة المطر فوق خلفية سطح المكتب. على Windows استخدم Win+D لإظهار سطح المكتب.

## التنزيل والبناء

تنتج GitHub Actions حزم Windows وLinux وmacOS بمعماريتي Apple Silicon وIntel. افتح **Actions → Build desktop apps** ثم اختر تشغيلًا ناجحًا وحمّل الحزمة المناسبة من **Artifacts**.

على الماك فك ضغط الحزمة وافتح Matr.app. التوقيع محلي تجريبي، ولم تُوثّق الحزمة لدى Apple. على Linux فك ضغط tar.gz وشغّل `./matr` من داخل المجلد. احتفظ بمجلد assets بجوار الملف التنفيذي.

### بناء المصدر

يتطلب Rust stable. على Windows تحتاج Visual Studio Build Tools وWindows SDK.

على Ubuntu وDebian ثبّت مكتبات البناء التالية

```sh
sudo apt install build-essential pkg-config libgtk-3-dev libgtk-layer-shell-dev libayatana-appindicator3-dev libasound2-dev libxdo-dev
cargo build --release --locked
```

على macOS ثبّت Xcode Command Line Tools ثم نفّذ

```sh
xcode-select --install
bash scripts/package-macos.sh
```

يمكن بناء حزمة Linux باستخدام `bash scripts/package-linux.sh`. تحتاج النسخة المشغّلة مكتبات GTK 3 وAppIndicator وALSA، وتحتاج طبقة شفافة فعالة في جلسة X11 أو دعم layer-shell في Wayland. جلسات GNOME Wayland التي لا تدعم layer-shell غير مدعومة حاليًا. قد تتطلب أيقونة GNOME إضافة لدعم AppIndicator.

مصادر المؤثرات وتراخيصها في [NOTICE.txt](NOTICE.txt).

