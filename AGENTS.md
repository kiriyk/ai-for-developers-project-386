# Правила проекта

- Перед завершением изменений запускай `mise run check`.
- Пиши сообщения коммитов в формате [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) — `тип(область): описание`. Область необязательна. Примеры: `feat: add booking`, `fix(api): reject overlapping slots`, `ci: run project checks`. Для несовместимых изменений добавляй `!` перед двоеточием или секцию `BREAKING CHANGE:`.
- В коммитах реализации указывай связанные тикеты в теле сообщения, например `Refs #11`.
- При выборе новых инструментов проверок сверяйся с [Dev Quality Gates](https://github.com/mokevnin/dev-quality-gates).

## Генерация API

- Меняй контракт в `api/main.tsp` и обновляй артефакты командой `mise run generate`.
- `api/openapi.yaml`, `backend/generated/` и `frontend/src/api/generated/` генерируются автоматически. Ручные правки этих путей запрещены.

## Ветки и worktree

- Перед правками проверь `git status --short --branch` и `git worktree list`. Начатую задачу продолжай в её ветке и worktree.
- Независимую задачу начинай в новой ветке от `main`, обновлённой через `git pull --ff-only`. Если в worktree с `main` есть незакоммиченные правки, обнови `origin/main` командой `git fetch origin` и возьми её за базу.
- Для параллельной задачи используй отдельное worktree. Если текущая копия содержит правки другой задачи, оставь их на месте и создай worktree для новой ветки.
- Зависимую ветку создавай от ветки предшествующей задачи, пока она не в `main`. Базой зависимого PR укажи ветку предшествующей задачи. После слияния предшествующего PR переключи базу зависимого PR на `main`.
- Коммиты задач делай в рабочих ветках. Изменения попадают в `main` через PR. Коммит и пуш требуют явного разрешения на каждое действие.

## Agent skills

### Issue tracker

Читайте и публикуйте задачи в GitHub Issues. См. `docs/agents/issue-tracker.md`.

### Triage labels

При разборе задач используйте метки из `docs/agents/triage-labels.md`.

### Domain docs

Один доменный контекст. Перед изучением кода см. `docs/agents/domain.md`.
