"""Inference provider catalog for the Suwon-si built-in engine.

Every provider the operator uses is configured on its own: its own wire
dialect, endpoint, model list and credential reference. Nothing here picks a
provider for the operator, and the engine never falls back to a default
provider. A local runtime and a hosted API are the same kind of record.

The dialect names are the upstream engine's wire protocols
(`openai-completions`, `openai-responses`, `anthropic-messages`,
`google-generative-ai`). A local runtime that speaks an OpenAI-compatible HTTP
API uses `openai-completions`; the endpoint differs per runtime, which is why
each runtime is its own catalog entry instead of one shared "local" entry.

Credential handling: a provider row carries the *name* of an environment
variable, never a secret. The engine supervisor resolves the secret from the
OS credential store and places it in the engine child process environment
under that name. The variable name always contains ``KEY`` so that upstream
name-based scrubbers drop it from tool subprocess environments.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field
from typing import Dict, Iterable, List, Optional

#: Upstream engine wire dialects.
API_OPENAI_COMPLETIONS = 'openai-completions'
API_OPENAI_RESPONSES = 'openai-responses'
API_ANTHROPIC_MESSAGES = 'anthropic-messages'
API_GOOGLE_GENERATIVE_AI = 'google-generative-ai'

SUPPORTED_APIS = (
    API_OPENAI_COMPLETIONS,
    API_OPENAI_RESPONSES,
    API_ANTHROPIC_MESSAGES,
    API_GOOGLE_GENERATIVE_AI,
)

#: Dialects whose endpoint requires a credential of its own. An
#: OpenAI-compatible endpoint accepts a placeholder for a local server that
#: does not check the key but still insists on one being present.
CREDENTIAL_REQUIRED_APIS = (API_ANTHROPIC_MESSAGES, API_GOOGLE_GENERATIVE_AI)

#: The value sent to a local server that ignores the key. The upstream
#: OpenAI-compatible client refuses to send a request without an API key or
#: an Authorization header, so a keyless local runtime needs one.
LOCAL_PLACEHOLDER_CREDENTIAL = 'sk-local-placeholder'


def requires_credential(api: str) -> bool:
    """Whether the endpoint rejects a request that carries no usable credential."""
    return api in CREDENTIAL_REQUIRED_APIS

#: Every Suwon-si provider route is namespaced so it can never collide with a
#: route owned by another upstream adapter.
ROUTE_PREFIX = 'suwon-'

#: Prefix of the environment variable that carries one provider's secret to
#: the engine process.
CREDENTIAL_ENV_PREFIX = 'SUWON_LLM_KEY_'

_SLUG_RE = re.compile(r'[^a-z0-9]+')


def slug(value: str) -> str:
    """Normalize a provider or agent name into a route-key segment."""
    cleaned = _SLUG_RE.sub('-', value.strip().lower()).strip('-')
    return cleaned or 'provider'


def route_key(provider_id: str) -> str:
    """Return the engine route key for a stored provider row."""
    return ROUTE_PREFIX + slug(provider_id)


def provider_route(template_key: str, provider_id: str) -> str:
    """Return the engine route key for a newly created provider.

    The template key keeps the route readable and the provider's own
    identifier keeps two providers of the same template apart.
    """
    return f'{ROUTE_PREFIX}{slug(template_key)}-{slug(provider_id)[:6]}'


def credential_env(name: str) -> str:
    """Return the environment variable name that carries a provider's secret."""
    return CREDENTIAL_ENV_PREFIX + slug(name).replace('-', '_').upper()


@dataclass(frozen=True)
class ProviderTemplate:
    """One provider the catalog knows how to configure.

    ``base_url`` is a starting point the operator confirms or replaces. An
    empty ``base_url`` means the operator supplies the endpoint; Suwon-si does
    not guess a port for a runtime whose default it does not know.
    """

    key: str
    display_name: str
    api: str
    base_url: str = ''
    requires_key: bool = True
    keyless_ok: bool = False
    notes: str = ''


#: Local runtimes and self-hosted gateways. All speak an OpenAI-compatible
#: chat API unless noted. Every one of them is a separate provider record.
LOCAL_TEMPLATES: tuple[ProviderTemplate, ...] = (
    ProviderTemplate(
        key='llama-cpp', display_name='llama.cpp server', api=API_OPENAI_COMPLETIONS,
        base_url='http://127.0.0.1:8080/v1', requires_key=False, keyless_ok=True,
        notes='llama-server with --host and an OpenAI-compatible router.',
    ),
    ProviderTemplate(
        key='lm-studio', display_name='LM Studio', api=API_OPENAI_COMPLETIONS,
        base_url='http://127.0.0.1:1234/v1', requires_key=False, keyless_ok=True,
        notes='LM Studio local server. Start it from the Developer tab.',
    ),
    ProviderTemplate(
        key='ollama', display_name='Ollama', api=API_OPENAI_COMPLETIONS,
        base_url='http://127.0.0.1:11434/v1', requires_key=False, keyless_ok=True,
        notes='Ollama serves an OpenAI-compatible API under /v1.',
    ),
    ProviderTemplate(
        key='vllm', display_name='vLLM', api=API_OPENAI_COMPLETIONS,
        base_url='http://127.0.0.1:8000/v1', requires_key=False, keyless_ok=True,
        notes='vLLM OpenAI-compatible server. The port follows the launch flag.',
    ),
    ProviderTemplate(
        key='sglang', display_name='SGLang', api=API_OPENAI_COMPLETIONS,
        base_url='http://127.0.0.1:30000/v1', requires_key=False, keyless_ok=True,
        notes='SGLang runtime server.',
    ),
    ProviderTemplate(
        key='mlx-lm', display_name='MLX LM server', api=API_OPENAI_COMPLETIONS,
        base_url='http://127.0.0.1:8080/v1', requires_key=False, keyless_ok=True,
        notes='mlx_lm.server exposes an OpenAI-compatible API.',
    ),
    ProviderTemplate(
        key='docker-model-runner', display_name='Docker Model Runner',
        api=API_OPENAI_COMPLETIONS, base_url='http://127.0.0.1:12434/engines/v1',
        requires_key=False, keyless_ok=True,
        notes='Docker Desktop model runner, OpenAI-compatible engine route.',
    ),
    ProviderTemplate(
        key='lemonade', display_name='Lemonade Server', api=API_OPENAI_COMPLETIONS,
        base_url='http://127.0.0.1:8000/api/v1', requires_key=False, keyless_ok=True,
        notes='Lemonade server OpenAI-compatible route.',
    ),
    ProviderTemplate(
        key='unsloth-desktop', display_name='Unsloth Desktop', api=API_OPENAI_COMPLETIONS,
        base_url='', requires_key=False, keyless_ok=True,
        notes='Confirm the endpoint Unsloth Desktop prints when it starts serving.',
    ),
    ProviderTemplate(
        key='draw-things', display_name='Draw Things', api=API_OPENAI_COMPLETIONS,
        base_url='', requires_key=False, keyless_ok=True,
        notes='Enable the local OpenAI-compatible server in Draw Things.',
    ),
    ProviderTemplate(
        key='litellm-proxy', display_name='LiteLLM proxy', api=API_OPENAI_COMPLETIONS,
        base_url='http://127.0.0.1:4000/v1', requires_key=True,
        notes='A self-hosted LiteLLM router; it fronts many providers at once.',
    ),
)

#: Hosted APIs. Each is a separate provider record with its own credential.
HOSTED_TEMPLATES: tuple[ProviderTemplate, ...] = (
    ProviderTemplate(
        key='deepseek', display_name='DeepSeek', api=API_ANTHROPIC_MESSAGES,
        base_url='https://api.deepseek.com/anthropic', requires_key=True,
        notes='DeepSeek Anthropic-compatible endpoint.',
    ),
    ProviderTemplate(
        key='anthropic', display_name='Anthropic', api=API_ANTHROPIC_MESSAGES,
        base_url='https://api.anthropic.com', requires_key=True,
        notes='Anthropic Messages API.',
    ),
    ProviderTemplate(
        key='openai', display_name='OpenAI', api=API_OPENAI_RESPONSES,
        base_url='https://api.openai.com/v1', requires_key=True,
        notes='OpenAI Responses API.',
    ),
    ProviderTemplate(
        key='gemini', display_name='Google Gemini', api=API_GOOGLE_GENERATIVE_AI,
        base_url='https://generativelanguage.googleapis.com/v1beta', requires_key=True,
        notes='Google Generative Language API.',
    ),
    ProviderTemplate(
        key='openrouter', display_name='OpenRouter', api=API_OPENAI_COMPLETIONS,
        base_url='https://openrouter.ai/api/v1', requires_key=True,
        notes='OpenRouter aggregates many models behind one OpenAI-compatible route.',
    ),
    ProviderTemplate(
        key='groq', display_name='Groq', api=API_OPENAI_COMPLETIONS,
        base_url='https://api.groq.com/openai/v1', requires_key=True,
        notes='Groq OpenAI-compatible route.',
    ),
    ProviderTemplate(
        key='together', display_name='Together AI', api=API_OPENAI_COMPLETIONS,
        base_url='https://api.together.xyz/v1', requires_key=True,
        notes='Together AI OpenAI-compatible route.',
    ),
    ProviderTemplate(
        key='moonshot', display_name='Moonshot Kimi', api=API_OPENAI_COMPLETIONS,
        base_url='https://api.moonshot.cn/v1', requires_key=True,
        notes='Moonshot OpenAI-compatible route.',
    ),
    ProviderTemplate(
        key='zhipu', display_name='Zhipu GLM', api=API_OPENAI_COMPLETIONS,
        base_url='https://open.bigmodel.cn/api/paas/v4', requires_key=True,
        notes='Zhipu GLM OpenAI-compatible route.',
    ),
    ProviderTemplate(
        key='minimax', display_name='minimax', api=API_OPENAI_COMPLETIONS,
        base_url='https://api.minimax.chat/v1', requires_key=True,
        notes='minimax OpenAI-compatible route.',
    ),
    ProviderTemplate(
        key='xai', display_name='xAI', api=API_OPENAI_COMPLETIONS,
        base_url='https://api.x.ai/v1', requires_key=True,
        notes='xAI OpenAI-compatible route.',
    ),
)

ALL_TEMPLATES: tuple[ProviderTemplate, ...] = LOCAL_TEMPLATES + HOSTED_TEMPLATES

TEMPLATES_BY_KEY: Dict[str, ProviderTemplate] = {t.key: t for t in ALL_TEMPLATES}


def template_for(provider_id: str) -> Optional[ProviderTemplate]:
    """Return the catalog template a stored provider row was created from."""
    return TEMPLATES_BY_KEY.get(provider_id)


@dataclass
class ProviderRoute:
    """A stored provider row, rendered into one engine provider route."""

    provider_id: str
    display_name: str
    api: str
    base_url: str
    models: List[str] = field(default_factory=list)
    credential_ref: Optional[str] = None
    compat: Dict[str, object] = field(default_factory=dict)
    #: The engine route key. Stored with the row so it never changes. An empty
    #: value means the route has not been assigned yet.
    route: str = ''

    @property
    def effective_route(self) -> str:
        """The route key this provider row serves."""
        return self.route or route_key(self.provider_id)

    @property
    def credential_env(self) -> str:
        return credential_env(self.effective_route)

    def model_ids(self) -> List[str]:
        seen: List[str] = []
        for model in self.models:
            if model and model not in seen:
                seen.append(model)
        return seen


def validate_provider(route: ProviderRoute) -> List[str]:
    """Return the reasons a provider row cannot be used, in operator terms."""
    problems: List[str] = []
    if route.api not in SUPPORTED_APIS:
        problems.append(f'Unsupported wire dialect: {route.api}')
    if not route.base_url:
        problems.append('No endpoint configured')
    elif not route.base_url.startswith(('http://', 'https://')):
        problems.append('The endpoint must be an http or https URL')
    if not route.model_ids():
        problems.append('No model configured for this provider')
    return problems


def _yaml_scalar(value: str) -> str:
    """Quote a string for the engine's patch document."""
    escaped = value.replace('\\', '\\\\').replace('"', '\\"')
    return f'"{escaped}"'


def provider_patch_rows(routes: Iterable[ProviderRoute]) -> List[dict]:
    """Render provider rows for the engine's composition overlay.

    Each row is an upstream ``llm-pi-ai/provider`` entry. A row declares its
    own dialect, endpoint, model list and credential reference, so it does not
    depend on any ambient provider catalog and never inherits another
    provider's endpoint or protocol.
    """
    rows: List[dict] = []
    for route in routes:
        if validate_provider(route):
            continue
        config: dict = {
            'provider': route.effective_route,
            'displayName': route.display_name,
            'api': route.api,
            'baseURL': route.base_url,
            'apiKeyEnv': route.credential_env,
            'models': [{'id': model} for model in route.model_ids()],
        }
        if route.compat:
            config['compat'] = route.compat
        rows.append({
            'id': f"suwon-provider-{slug(route.provider_id)}",
            'name': '@deepseek-ai/dsh-llm-pi-ai/provider',
            'config': config,
        })
    return rows


def provider_patch_operation(routes: Iterable[ProviderRoute]) -> Dict[str, List[dict]]:
    """Render the provider rows as an insert operation of the overlay.

    A provider row is a new row of the engine's provider plugin, so it is
    inserted rather than used to update an existing row.
    """
    return {'insert': provider_patch_rows(routes)}
