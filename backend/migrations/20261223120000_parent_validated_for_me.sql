-- Une tâche normale garde maintenant la validation personnelle de qui a fini ses sous-tâches « par personne ».
-- Les lignes laissées par d'anciennes tâches « par personne » redevenues normales n'ont plus de sens.
DELETE FROM task_validations v USING tasks_all t WHERE t.id = v.task_id AND NOT t.is_per_person;
