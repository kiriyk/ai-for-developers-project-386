# GitHub Issues

Задачи и спецификации Окошка хранятся в GitHub Issues репозитория `kiriyk/ai-for-developers-project-386`. Выполняйте команды `gh` из корня проекта. Перед первой публикацией за сессию проверьте целевой репозиторий командой `gh repo view --json nameWithOwner`.

## Задачи

- Читайте задачу и обсуждение через `gh issue view <номер> --json number,title,body,labels,comments`.
- Ищите задачи через `gh issue list --state open`, при необходимости добавьте `--label`.
- Публикуйте задачу или спецификацию через `gh issue create --title "..." --body-file <файл>`.
- Привязывайте подзадачи через `gh issue create --parent <родитель> ...` или `gh issue edit <родитель> --add-sub-issue <подзадача>`.
- Указывайте зависимости через `gh issue create --blocked-by <блокер> ...` или `gh issue edit <задача> --add-blocked-by <блокер>`. Задача готова к началу, когда все блокирующие задачи закрыты.
- Проверяйте число открытых блокеров через `gh issue view <номер> --json blockedBy --jq '[.blockedBy.nodes[] | select(.state == "OPEN")] | length'`.
- Меняйте метки через `gh issue edit <номер> --add-label <метка>` или `--remove-label <метка>`.
- Публикуйте комментарии через `gh issue comment <номер> --body-file <файл>`. При закрытии сначала опубликуйте объяснение, затем выполните `gh issue close <номер>`.

## Разбор внешних pull request

**PRs as a request surface: no.**

Если значение изменится на `yes`, применяйте к внешним PR те же метки и состояния через `gh pr view`, `gh pr diff`, `gh pr list`, `gh pr comment`, `gh pr edit` и `gh pr close`. Задачи и PR используют общую нумерацию. Для ссылки без типа сначала проверьте `gh pr view <номер>`, а затем при необходимости `gh issue view <номер>`.

## Wayfinder

- Храните карту в задаче с меткой `wayfinder:map`, а её элементы — в подзадачах. Используйте `wayfinder:research`, `wayfinder:prototype`, `wayfinder:grilling` или `wayfinder:task` по типу работы.
- Выбирайте первую открытую подзадачу по порядку карты, у которой нет исполнителя и открытых блокеров. Получите список подзадач через `gh api --paginate 'repos/{owner}/{repo}/issues/<номер карты>/sub_issues'`.
- Возьмите подзадачу через `gh issue edit <номер> --add-assignee @me`. По завершении опубликуйте результат, закройте подзадачу и добавьте краткую запись со ссылкой в раздел решений на карте.
