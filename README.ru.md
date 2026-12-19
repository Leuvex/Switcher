<h1 align="center">Switcher</h1>

<p align="center">
  <strong>Переключает раскладку и исправляет опечатки при наборе текста</strong><br>
  Русский и английский · Работает без интернета
</p>

<p align="center">
  <a href="https://github.com/Leuvex/switcher/releases/latest"><img src="https://img.shields.io/github/v/release/Leuvex/switcher?style=for-the-badge&amp;label=%D0%A1%D0%BA%D0%B0%D1%87%D0%B0%D1%82%D1%8C&amp;color=2255c3&amp;labelColor=193e96&amp;logo=github&amp;logoColor=white" alt="Скачать последнюю версию Switcher"></a>
  <a href="https://github.com/Leuvex/switcher/wiki/Installation-RU"><img src="https://img.shields.io/badge/%D0%9A%D0%B0%D0%BA_%D1%83%D1%81%D1%82%D0%B0%D0%BD%D0%BE%D0%B2%D0%B8%D1%82%D1%8C-334155?style=for-the-badge" alt="Как установить"></a>
  <a href="https://github.com/Leuvex/switcher/wiki/Hotkeys-RU"><img src="https://img.shields.io/badge/%D0%93%D0%BE%D1%80%D1%8F%D1%87%D0%B8%D0%B5_%D0%BA%D0%BB%D0%B0%D0%B2%D0%B8%D1%88%D0%B8-334155?style=for-the-badge" alt="Горячие клавиши"></a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows_10_%7C_11-15579C?style=flat-square&amp;logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIyNCIgaGVpZ2h0PSIyNCIgdmlld0JveD0iMCAwIDI0IDI0Ij48cGF0aCBmaWxsPSJ3aGl0ZSIgZD0iTTIgMmg5djlIMnptMTEgMGg5djloLTl6TTIgMTNoOXY5SDJ6bTExIDBoOXY5aC05eiIvPjwvc3ZnPg%3D%3D&amp;logoColor=white" alt="Windows 10 / 11">
  <img src="https://img.shields.io/badge/Rust-383E48?style=flat-square&amp;logo=rust&amp;logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/%D0%98%D0%98_%D0%BD%D0%B0_%D0%9F%D0%9A-176655?style=flat-square&amp;logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIyNCIgaGVpZ2h0PSIyNCIgdmlld0JveD0iMCAwIDI0IDI0Ij48cGF0aCBmaWxsPSJub25lIiBzdHJva2U9IndoaXRlIiBzdHJva2Utd2lkdGg9IjIiIGQ9Ik01IDVoMTR2MTRINXpNOSA5aDZ2Nkg5ek05IDF2NG02LTR2NE05IDE5djRtNi00djRNMSA5aDRtLTQgNmg0bTE0LTZoNG0tNCA2aDQiLz48L3N2Zz4%3D&amp;logoColor=white" alt="ИИ на ПК">
</p>

<div align="center">

[English](README.md) · **Русский**

</div>

## Набрали `ghbdtn` вместо `привет`?

Нажмите <kbd>Пробел</kbd>. Switcher исправит слово и переключит раскладку на русскую. Следующее слово можно сразу печатать по-русски.

| Вы набрали | Получилось | Что изменилось |
| :--- | :--- | :--- |
| `руддщ` | `hello` | Раскладка |
| `жызнь` | `жизнь` | Орфография |
| `ка кдела` | `как дела` | Положение пробела |
| `привет ,как` | `привет, как` | Пробел после запятой |
| `сколько осталось свободной памят` | `сколько осталось свободной памяти` | Окончание слова |

**Хотите вернуть свой вариант?** Сразу после замены нажмите <kbd>Pause</kbd>. Для ручной смены раскладки последнего слова нажмите эту же клавишу **до пробела**. На ноутбуке без <kbd>Pause</kbd> можно [назначить другую клавишу](https://github.com/Leuvex/switcher/wiki/Hotkeys-RU).

## Как помогает встроенный ИИ

У опечатки `памят` есть несколько возможных исправлений. В сочетании «сколько осталось свободной…» подходит **памяти**, хотя само по себе слово **память** тоже написано правильно. Чтобы выбрать подходящий вариант, Switcher учитывает до шести предыдущих слов.

Проверка работает на вашем компьютере. В тесте Switcher 0.3.1 для Windows x64 движок на Rust тратил на проверку слова **меньше 2 мс** в 95% случаев. Время измеряли на 210 119 примерах, без учёта задержки редактора.

## Какую версию скачать

Откройте [последний выпуск](https://github.com/Leuvex/switcher/releases/latest) и найдите раздел **Assets**. Большинству пользователей подойдёт файл, имя которого заканчивается на **`Setup-x64.exe`**.

| Ваша система | С установкой | Без установки |
| :--- | :--- | :--- |
| Windows 11 или Windows 10, 64 бита | `Setup-x64.exe` | `Portable-x64.zip` |
| Windows 10, 32 бита | `Setup-x86.exe` | `Portable-x86.zip` |

Для запуска без установки распакуйте весь архив и откройте `Switcher.exe`. Чтобы изменить настройки, нажмите значок Switcher рядом с часами. Язык можно выбрать в разделе **Основное → Язык интерфейса**.

<details>
<summary><strong>Посмотреть окно настроек</strong></summary>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/ru-RU/settings-dark.png">
    <img src="images/ru-RU/settings-light.png" width="760" alt="Настройки Switcher на русском: раскладка, исправление опечаток, ИИ и горячая клавиша">
  </picture>
</p>

[Как настроить исправления, звук и паузу](https://github.com/Leuvex/switcher/wiki/Settings-RU)

</details>

## Частые вопросы (FAQ)

<details>
<summary><strong>Куда отправляется мой текст?</strong></summary>

Никуда. Switcher проверяет текст на компьютере и не отправляет на сервер ни введённые слова, ни личные правила, ни статистику использования. Для проверки не нужны интернет и учётная запись.

[Какой текст доступен программе](https://github.com/Leuvex/switcher/wiki/Privacy-RU)

</details>

<details>
<summary><strong>Что Switcher запоминает, когда я отменяю исправление?</strong></summary>

Switcher не ведёт историю набранных предложений. Для отмены он ненадолго держит в памяти исходное слово и замену. Если включено **Запоминать отмены по горячей клавише**, нажатие <kbd>Pause</kbd> после автозамены может сохранить запрет на эту пару слов. Посмотреть и удалить такие правила можно на вкладке [Обучение](https://github.com/Leuvex/switcher/wiki/Learning-RU).

</details>

<details>
<summary><strong>Можно ли отключить ИИ и оставить проверку по словарю?</strong></summary>

Да. На вкладке **Основное** снимите флажок **Использовать ИИ для исправления опечаток**. Словарная проверка и смена раскладки продолжат работать. Чтобы ИИ не учитывал соседние слова, снимите флажок **Учитывать контекст**.

</details>

<details>
<summary><strong>Нужна ли отдельная видеокарта?</strong></summary>

Нет. Модель входит в состав программы и работает на процессоре. Устанавливать Python или скачивать дополнительные файлы не нужно.

</details>

<details>
<summary><strong>Проверяет ли Switcher пароли?</strong></summary>

Switcher пропускает поля, которые Windows распознаёт как парольные. Если сайт просит ввести секретный код в обычное текстовое поле, перед вводом выберите **Пауза на 15 минут** в меню значка рядом с часами.

</details>

<details>
<summary><strong>Как отключить исправления в одной программе?</strong></summary>

Откройте вкладку [Приложения](https://github.com/Leuvex/switcher/wiki/Applications-RU) и добавьте программу в исключения. Если включена проверка во всех приложениях, сначала отключите её. Сохранённый список снова вступит в силу.

</details>

<details>
<summary><strong>Как сохранить фамилию или название проекта без изменений?</strong></summary>

Добавьте слово в личный словарь на вкладке **Обучение**. Там же можно настроить автозамену, например разворачивать `спс` в `спасибо`. Для распространённых технических терминов на вкладке **Основное** есть отдельный флажок **Сохранять IT-термины без изменений**.

</details>

[Справка](https://github.com/Leuvex/switcher/wiki/Home-RU) · [Решение проблем](https://github.com/Leuvex/switcher/wiki/Troubleshooting-RU) · [История версий](https://github.com/Leuvex/switcher/releases)

<details>
<summary><strong>Сборка из исходников и участие в проекте</strong></summary>

Установите Rust, Visual Studio Build Tools с компонентами C++ и Windows SDK. В каталоге проекта выполните:

```powershell
cargo build --release --locked
```

Словари и модель встроятся в `Switcher.exe` при сборке.

[Добавить перевод](locales/README.md) · [Участие в проекте](CONTRIBUTING.md) · [Безопасность](SECURITY.md) · [Правила общения](CODE_OF_CONDUCT.md) · [Доступность](ACCESSIBILITY.md)

</details>

Исходный код: [MIT](LICENSE). [Лицензии словарей, модели и сторонних данных](dictionaries/NOTICE.txt).
