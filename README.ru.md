<h1 align="center">Switcher</h1>

<p align="center">
  <strong>Переключает раскладку и исправляет опечатки при наборе текста</strong><br>
  Русский и английский · Работает без интернета
</p>

<div align="center">

[English](README.md) · **Русский**

</div>

<p align="center">
  <img src="https://img.shields.io/badge/Windows_10_%7C_11-0969da?style=flat-square&amp;logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIyNCIgaGVpZ2h0PSIyNCIgdmlld0JveD0iMCAwIDI0IDI0Ij48cGF0aCBmaWxsPSJ3aGl0ZSIgZD0iTTIgMmg5djlIMnptMTEgMGg5djloLTl6TTIgMTNoOXY5SDJ6bTExIDBoOXY5aC05eiIvPjwvc3ZnPg%3D%3D&amp;logoColor=white" alt="Windows 10 / 11">
  <img src="https://img.shields.io/badge/Rust-3d444d?style=flat-square&amp;logo=rust&amp;logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/%D0%98%D0%98_%D0%BD%D0%B0_%D0%9F%D0%9A-1a7f37?style=flat-square&amp;logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIyNCIgaGVpZ2h0PSIyNCIgdmlld0JveD0iMCAwIDI0IDI0Ij48cGF0aCBmaWxsPSJub25lIiBzdHJva2U9IndoaXRlIiBzdHJva2Utd2lkdGg9IjIiIGQ9Ik01IDVoMTR2MTRINXpNOSA5aDZ2Nkg5ek05IDF2NG02LTR2NE05IDE5djRtNi00djRNMSA5aDRtLTQgNmg0bTE0LTZoNG0tNCA2aDQiLz48L3N2Zz4%3D&amp;logoColor=white" alt="ИИ на ПК">
</p>

<p align="center">
  <a href="https://github.com/Leuvex/switcher/releases/latest"><img src="https://img.shields.io/github/v/release/Leuvex/switcher?style=for-the-badge&amp;label=%D0%A1%D0%BA%D0%B0%D1%87%D0%B0%D1%82%D1%8C&amp;color=1a7f37&amp;labelColor=116329&amp;logo=github&amp;logoColor=white" alt="Скачать последнюю версию Switcher"></a>
  <a href="https://github.com/Leuvex/switcher/wiki/Installation-RU"><img src="https://img.shields.io/badge/%D0%9A%D0%B0%D0%BA_%D1%83%D1%81%D1%82%D0%B0%D0%BD%D0%BE%D0%B2%D0%B8%D1%82%D1%8C-3d444d?style=for-the-badge" alt="Как установить"></a>
  <a href="https://github.com/Leuvex/switcher/wiki/Hotkeys-RU"><img src="https://img.shields.io/badge/%D0%93%D0%BE%D1%80%D1%8F%D1%87%D0%B8%D0%B5_%D0%BA%D0%BB%D0%B0%D0%B2%D0%B8%D1%88%D0%B8-3d444d?style=for-the-badge" alt="Горячие клавиши"></a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="images/ru-RU/typing-dark.png">
    <source media="(prefers-reduced-motion: reduce)" srcset="images/ru-RU/typing-light.png">
    <source media="(prefers-color-scheme: dark)" srcset="images/ru-RU/typing-dark.gif">
    <img src="images/ru-RU/typing-light.gif" width="912" alt="Switcher меняет ghbdtn на Привет, исправляет пробел в «Как дела?» и выбирает «памяти» по контексту.">
  </picture>
</p>

## Исправления при наборе

Наберите `ghbdtn` и нажмите <kbd>Пробел</kbd>. Switcher заменит слово на `Привет` и переключит раскладку на русскую. Следующее слово можно печатать сразу.

**Чтобы вернуть исходное слово**, нажмите <kbd>Pause</kbd> сразу после замены. Эта же клавиша **до пробела** меняет раскладку последнего слова вручную. Если на клавиатуре нет <kbd>Pause</kbd>, [назначьте другую клавишу](https://github.com/Leuvex/switcher/wiki/Hotkeys-RU).

### Как помогает встроенный ИИ

В примере выше у `памят` есть два похожих исправления: `память` и `памяти`. По словам «сколько осталось свободной» Switcher выбирает **памяти**. Модель учитывает до шести предыдущих слов и работает на процессоре. Текст остаётся на компьютере.

<details>
<summary>Ещё примеры исправлений</summary>

| Вы набрали | Получилось | Что изменилось |
| :--- | :--- | :--- |
| `руддщ` | `hello` | Раскладка |
| `жызнь` | `жизнь` | Орфография |
| `ка кдела` | `как дела` | Положение пробела |
| `привет ,как` | `привет, как` | Пробелы вокруг запятой |

</details>

## Скорость и расход памяти

В тесте при наборе текста с ИИ Switcher использовал в среднем **меньше 1% CPU** и около **105 МиБ оперативной памяти**. От отпускания пробела до появления исправления проходило **16,4 мс** (медиана по 48 заменам).

Мы проверили [Switcher 0.3.1 x64](https://github.com/Leuvex/switcher/releases/tag/v0.3.1) в Windows 10. Результаты зависят от компьютера и редактора.

| Режим | Средняя загрузка CPU | Память¹ |
| :--- | ---: | ---: |
| В фоне до набора, 60 с | 0,06% | 101 МиБ |
| При наборе, 57 с | 0,89% | 105 МиБ |
| В фоне после набора, 65 с | 0,01% | 105 МиБ |

¹ Для каждого замера мы сложили память всех процессов Switcher с учётом их доли общих страниц. В таблице приведена медиана этих оценок. Диспетчер задач может показывать другое значение.

<details>
<summary><strong>Сколько ресурсов добавляет ИИ и как проходил тест</strong></summary>

В отдельном тесте движок на Rust обработал один и тот же набор из 210 119 примеров в каждом режиме. С ИИ проверка слова заняла в среднем на **0,13 мс** больше, а пиковый объём памяти процесса вырос на **25,2 МиБ**.

| Движок | Без ИИ | С ИИ |
| :--- | ---: | ---: |
| Среднее время проверки слова | 0,37 мс | 0,50 мс |
| 95-й процентиль | 1,07 мс | 1,41 мс |
| Пиковая память процесса | 93,8 МиБ | 119,0 МиБ |

Здесь измеряли время выбора исправления без участия редактора. Пиковая память относится к отдельному процессу тестирования. Прибавлять её к расходу памяти запущенной программы не нужно.

Для замера при наборе в стандартном поле ввода Windows автоматически повторили шесть примеров по 12 раз. Switcher исправил 48 опечаток и оставил без изменений 24 правильно набранных слова. Параллельно шёл тест движка. В расчёт нагрузки при наборе вошли только процессы установленного Switcher.

</details>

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
