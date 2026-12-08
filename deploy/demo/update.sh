#!/bin/sh
# Mise à jour automatique de la démo Looty (docker-compose.demo.yml). À lancer depuis le dossier de la démo, par cron :
#   20 * * * * cd ~/docker/looty-demo && sh update.sh >> update.log 2>&1
#
# Une ligne par exécution (UTC) : résultat, versions des images looty-*, images supprimées, espace disque.
# Étapes : pull des images, « up -d » (Compose ne recrée que les conteneurs dont l'image a changé), attente de la santé
# des services, suppression des seules images orphelines de ce projet, contrôle du disque.
# Un échec (service non sain après la mise à jour, pull impossible, disque au-dessus du seuil) est écrit dans le journal,
# envoyé à DEMO_ALERT_URL s'il est défini, et le script sort avec le code 1.
#
# Variables d'environnement (celles de la ligne cron ou de l'environnement du shell) :
#   DEMO_DISK_MAX          seuil d'alerte disque, en % (défaut 90), pour « / » et pour la racine de Docker.
#   DEMO_ALERT_URL         URL de notification (ntfy : corps en texte brut). Vide : pas d'alerte, seulement le journal.
#   DEMO_HEALTH_TIMEOUT    secondes d'attente de la santé de chaque service après « up » (défaut 180).
#   LOOTY_DEMO_RESET_HOUR  lue dans l'environnement ou dans .env (défaut 3). Pas de mise à jour pendant cette heure,
#                          pour ne pas redémarrer un service pendant la remise à zéro ; « off » ne saute aucune heure.
#                          L'heure est celle du système hôte : réglez le fuseau du serveur sur celui de la remise à zéro.
set -u

COMPOSE_FILE=docker-compose.demo.yml
DISK_MAX=${DEMO_DISK_MAX:-90}
HEALTH_TIMEOUT=${DEMO_HEALTH_TIMEOUT:-180}
ALERT_URL=${DEMO_ALERT_URL:-}
IMAGE_PREFIX=ghcr.io/untypequicode/looty-
IMAGE_SOURCE=https://github.com/untypequicode/looty
SERVICES="demo-backend demo-frontend demo-collaboration"

now() {
  date -u +%Y-%m-%dT%H:%M:%SZ
}

dc() {
  docker compose -f "$COMPOSE_FILE" "$@"
}

# Raisons d'échec, séparées par « ; ».
problems=""
problem() {
  if [ -z "$problems" ]; then
    problems=$1
  else
    problems="$problems; $1"
  fi
}

if [ ! -f "$COMPOSE_FILE" ]; then
  echo "$(now) status=fail reason=no-$COMPOSE_FILE-in-$(pwd)"
  exit 1
fi

# Une seule exécution à la fois (une mise à jour peut dépasser l'heure). mkdir est atomique et portable.
lock=.update.lock
if ! mkdir "$lock" 2>/dev/null; then
  echo "$(now) status=skip reason=previous-run-still-running"
  exit 0
fi
trap 'rmdir "$lock" 2>/dev/null' EXIT

reset=${LOOTY_DEMO_RESET_HOUR:-}
if [ -z "$reset" ]; then
  reset=$(sed -n 's/^LOOTY_DEMO_RESET_HOUR=//p' .env 2>/dev/null | tail -n 1)
fi
reset=${reset:-3}
if [ "$reset" != off ]; then
  hour=$(date +%H)
  hour=${hour#0}
  reset=${reset#0}
  reset=${reset:-0}
  if [ "$hour" = "$reset" ]; then
    echo "$(now) status=skip reason=reset-hour"
    exit 0
  fi
fi

# Identifiant de chaque image looty-* utilisée par la pile (vide si absente).
image_ids() {
  dc config --images 2>/dev/null | grep "^$IMAGE_PREFIX" | while read -r img; do
    echo "$img $(docker image inspect -f '{{.Id}}' "$img" 2>/dev/null)"
  done
}

# Versions publiées (label org.opencontainers.image.version posé par le CI), ex. « backend=0.81.0 frontend=0.81.0 ».
versions() {
  dc config --images 2>/dev/null | grep "^$IMAGE_PREFIX" | while read -r img; do
    name=${img#"$IMAGE_PREFIX"}
    name=${name%%:*}
    v=$(docker image inspect -f '{{index .Config.Labels "org.opencontainers.image.version"}}' "$img" 2>/dev/null)
    echo "$name=${v:-?}"
  done | tr '\n' ' ' | sed 's/ *$//'
}

# Santé d'un service : healthy, starting, unhealthy, ou l'état du conteneur s'il n'a pas de contrôle de santé.
health_of() {
  id=$(dc ps -q "$1" 2>/dev/null | head -n 1)
  if [ -z "$id" ]; then
    echo missing
    return
  fi
  docker inspect -f '{{if .State.Health}}{{.State.Health.Status}}{{else}}{{.State.Status}}{{end}}' "$id" 2>/dev/null
}

before=$(image_ids)

if ! out=$(dc pull --quiet 2>&1); then
  problem "pull-failed"
  echo "$out" >&2
fi

if ! out=$(dc up -d 2>&1); then
  problem "up-failed"
  echo "$out" >&2
fi

for svc in $SERVICES; do
  deadline=$(($(date +%s) + HEALTH_TIMEOUT))
  while :; do
    st=$(health_of "$svc")
    case $st in
      healthy)
        break
        ;;
      unhealthy)
        problem "$svc-unhealthy"
        break
        ;;
    esac
    if [ "$(date +%s)" -ge "$deadline" ]; then
      problem "$svc-$st-after-${HEALTH_TIMEOUT}s"
      break
    fi
    sleep 5
  done
done

after=$(image_ids)
changed=no
[ "$before" = "$after" ] || changed=yes

# Seules les images sans étiquette (remplacées par une version plus récente) et portant l'étiquette source de ce
# projet. Docker ne supprime jamais une image utilisée par un conteneur, même sans étiquette.
if ! prune_out=$(docker image prune -f --filter dangling=true \
  --filter "label=org.opencontainers.image.source=$IMAGE_SOURCE" 2>&1); then
  problem "prune-failed"
  echo "$prune_out" >&2
fi
reclaimed=$(echo "$prune_out" | sed -n 's/^Total reclaimed space: //p')

check_disk() {
  case $2 in
    '' | *[!0-9]*)
      problem "$1-disk-unreadable"
      ;;
    *)
      if [ "$2" -gt "$DISK_MAX" ]; then
        problem "$1-disk-${2}%-over-${DISK_MAX}%"
      fi
      ;;
  esac
}

disk_pct() {
  df -P "$1" 2>/dev/null | awk 'NR == 2 { sub("%", "", $5); print $5 }'
}

root_pct=$(disk_pct /)
docker_root=$(docker info -f '{{.DockerRootDir}}' 2>/dev/null)
docker_pct=$(disk_pct "${docker_root:-/var/lib/docker}")
check_disk root "$root_pct"
check_disk docker "$docker_pct"

status=ok
[ -z "$problems" ] || status=fail
echo "$(now) status=$status changed=$changed versions=[$(versions)] reclaimed=${reclaimed:-0B} disk=/:${root_pct:-?}%,docker:${docker_pct:-?}%${problems:+ reason=$problems}"

if [ -n "$problems" ]; then
  if [ -n "$ALERT_URL" ] && command -v curl >/dev/null 2>&1; then
    curl -fsS -m 15 -H 'Title: Looty demo update' --data-binary "Looty demo: $problems" "$ALERT_URL" >/dev/null 2>&1 \
      || echo "$(now) alert-failed"
  fi
  exit 1
fi
exit 0
