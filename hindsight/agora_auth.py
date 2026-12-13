"""Aislamiento de memoria entre personas para Hindsight (extensiones de hindsight-api).

Hindsight no autentica por defecto: cualquier usuario local podía leer `person-<otra>`. Con esto:
- Tenant: cada pedido trae la clave de una persona (Authorization: Bearer <clave>); sin clave válida, 401.
  Las claves viven en ~/.hermes/.env de cada persona; acá solo su sha256 (archivo `keys`, una línea
  `<persona> <sha256>`, lo escribe installer/hs-key.sh como root).
- Validator: una persona solo toca sus bancos (`person-<p>`, `bot-<p>-*`) y los de proyecto (`project-*`).

Se activa con:
  HINDSIGHT_API_TENANT_EXTENSION=agora_auth:Tenant
  HINDSIGHT_API_TENANT_KEYS=/etc/agora/hindsight-keys
  HINDSIGHT_API_OPERATION_VALIDATOR_EXTENSION=agora_auth:Validator
  HINDSIGHT_API_OPERATION_VALIDATOR_KEYS=/etc/agora/hindsight-keys
"""

import hashlib
import hmac
import os

from hindsight_api.config import get_config
from hindsight_api.extensions.operation_validator import BankListResult, OperationValidatorExtension, ValidationResult
from hindsight_api.extensions.tenant import AuthenticationError, Tenant as _Tenant, TenantContext, TenantExtension

DEFAULT_KEYS = "/etc/agora/hindsight-keys"


def load_keys(path: str) -> dict[str, str]:
    """sha256 -> persona. Se relee en cada pedido (archivo chico): sumar una persona no pide reiniciar."""
    out = {}
    try:
        with open(path, encoding="utf-8") as f:
            for line in f:
                parts = line.split()
                if len(parts) == 2:
                    out[parts[1].lower()] = parts[0]
    except FileNotFoundError:
        pass
    return out


def persona_for(api_key: str | None, keys: dict[str, str]) -> str | None:
    if not api_key:
        return None
    digest = hashlib.sha256(api_key.encode()).hexdigest()
    for h, p in keys.items():
        if hmac.compare_digest(h, digest):
            return p
    return None


def owner_of(bank: str, personas) -> str | None:
    """Persona dueña de un banco privado; None si no es privado. En `bot-<p>-<bot>` gana el nombre más largo
    (así `bot-ana-x-y` es de `ana-x` si existe, y no de `ana`)."""
    if bank.startswith("person-"):
        return bank[len("person-"):]
    if bank.startswith("bot-"):
        match = [p for p in personas if bank.startswith(f"bot-{p}-")]
        return max(match, key=len) if match else ""
    return None


def allowed(persona: str | None, bank: str, personas) -> bool:
    if not persona or not bank:
        return False
    if bank.startswith("project-"):
        # shortcut: cualquier persona autenticada accede a bancos de proyecto; la membresía se valida en el
        # plugin. Hindsight corre como el anfitrión y no puede leer los marcadores de homes 700.
        return True
    return owner_of(bank, personas) == persona


class Tenant(TenantExtension):
    def __init__(self, config):
        super().__init__(config)
        self.path = config.get("keys", DEFAULT_KEYS)

    async def authenticate(self, context):
        persona = persona_for(context.api_key, load_keys(self.path))
        if not persona:
            raise AuthenticationError("Clave de Hindsight inválida o ausente")
        context.tenant_id = persona
        return TenantContext(schema_name=get_config().database_schema)

    async def list_tenants(self):
        return [_Tenant(schema=get_config().database_schema)]


def _check(self, ctx, *a, **k):
    rc = getattr(ctx, "request_context", None)
    bank = getattr(ctx, "bank_id", None)
    if rc is None or getattr(rc, "internal", False) or bank is None:
        return ValidationResult.accept()
    personas = set(load_keys(self.path).values())
    if allowed(rc.tenant_id, bank, personas):
        return ValidationResult.accept()
    return ValidationResult.reject(f"{rc.tenant_id or 'anónimo'} no puede usar el banco {bank}")


class Validator(OperationValidatorExtension):
    def __init__(self, config):
        super().__init__(config)
        self.path = config.get("keys", DEFAULT_KEYS)

    async def bank_list_scope(self, request_context):
        return None  # sin esto el listado muestra todos los bancos; así pasa por filter_bank_list

    async def filter_bank_list(self, ctx):
        personas = set(load_keys(self.path).values())
        who = getattr(ctx.request_context, "tenant_id", None)
        return BankListResult(banks=[b for b in ctx.banks if allowed(who, b["bank_id"], personas)])


# Todos los hooks validate_* y precheck (también los que agreguen versiones nuevas) pasan por _check.
for _name in dir(OperationValidatorExtension):
    if _name == "precheck" or _name.startswith("validate_"):
        async def _hook(self, ctx, *a, **k):
            return _check(self, ctx)
        _hook.__name__ = _name
        setattr(Validator, _name, _hook)
Validator.__abstractmethods__ = frozenset()

if __name__ == "__main__":  # autocomprobación: python agora_auth.py
    ps = {"ana", "ana-x", "bob"}
    assert allowed("ana", "person-ana", ps) and not allowed("bob", "person-ana", ps)
    assert allowed("ana", "bot-ana-asis", ps) and not allowed("ana", "bot-ana-x-asis", ps)
    assert allowed("ana-x", "bot-ana-x-asis", ps) and allowed("bob", "project-demo", ps)
    assert not allowed(None, "project-demo", ps) and not allowed("bob", "otro", ps)
    k = {hashlib.sha256(b"s3cr3t").hexdigest(): "ana"}
    assert persona_for("s3cr3t", k) == "ana" and persona_for("x", k) is None and persona_for(None, k) is None
    print("ok")
