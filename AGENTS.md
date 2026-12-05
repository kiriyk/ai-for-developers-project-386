# Правила проекта

- Перед началом новой задачи переключись на `main` и обнови её командой `git pull --ff-only`.
- Перед завершением изменений запускай `mise run check`.
- Пиши сообщения коммитов в формате [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) — `тип(область): описание`. Область необязательна. Примеры: `feat: add booking`, `fix(api): reject overlapping slots`, `ci: run project checks`. Для несовместимых изменений добавляй `!` перед двоеточием или секцию `BREAKING CHANGE:`.
- При выборе новых инструментов проверок сверяйся с [Dev Quality Gates](https://github.com/mokevnin/dev-quality-gates).

## Agent skills

### Issue tracker

Читайте и публикуйте задачи в GitHub Issues. См. `docs/agents/issue-tracker.md`.

### Triage labels

При разборе задач используйте метки из `docs/agents/triage-labels.md`.

### Domain docs

Один доменный контекст. Перед изучением кода см. `docs/agents/domain.md`.
