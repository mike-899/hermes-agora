#!/usr/bin/env bash
# Servidor Hindsight local (modo local_external para Hermes): Postgres embebido (pg0),
# embeddings/reranker locales y Claude Code (tu login de `claude`) como LLM de extracción.
# Solo escucha en 127.0.0.1: no tiene clave, así que no exponerlo a la red.
set -euo pipefail
export HINDSIGHT_API_HOST=127.0.0.1
export HINDSIGHT_API_PORT="${HINDSIGHT_API_PORT:-8888}"
export HINDSIGHT_API_LLM_PROVIDER=claude-code
export HINDSIGHT_API_LLM_MODEL="${HINDSIGHT_API_LLM_MODEL:-haiku}"
exec hindsight-api "$@"
