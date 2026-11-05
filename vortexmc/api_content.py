"""Bridge methods for Discover: search, versions and installs from Modrinth and CurseForge. Mixed into Api."""
from __future__ import annotations

from .api_util import bridge, require_dict, require_int, require_str
from .core.errors import ConfirmRequired, ValidationError
from .core.osutil import open_url
from .core.security import external_host
from .services.content_types import SLUG, SOURCES, SORTS, check_kind, page_host_ok
from .services.game import GameServices
from .services.loader_meta import LOADERS, SAFE as SAFE_ID

QUERY_MAX = 100


def _text(params: dict, key: str, default: str = "", max_len: int = 64) -> str:
    value = params.get(key, default)
    if not isinstance(value, str) or len(value) > max_len:
        raise ValidationError(f"{key} must be text of up to {max_len} characters")
    return value.strip()


def _version(params: dict, key: str) -> str:
    value = _text(params, key)
    if value and not SAFE_ID.match(value):
        raise ValidationError(f"Bad {key}")
    return value


class ContentApi:
    _ctx = None   # provided by Api
    _game: GameServices = None  # provided by Api

    @bridge
    def search_content(self, params):
        """One page of results. params: query, kind, sources, mc_version, loader, category, sort, page, show_incompatible."""
        p = require_dict(params, "params")
        sources = p.get("sources", list(SOURCES))
        if not isinstance(sources, list) or not all(s in SOURCES for s in sources):
            raise ValidationError("sources must be a list of modrinth and/or curseforge")
        loader = _text(p, "loader")
        if loader and loader not in LOADERS:
            raise ValidationError(f"Unknown loader: {loader}")
        category = _text(p, "category")
        if category and not SLUG.match(category):
            raise ValidationError("Bad category")
        sort = _text(p, "sort", "relevance")
        if sort not in SORTS:
            raise ValidationError(f"Unknown sort order: {sort}")
        return self._game.content.search(
            query=_text(p, "query", max_len=QUERY_MAX), kind=check_kind(p.get("kind", "mod")), sources=sources,
            mc=_version(p, "mc_version"), loader=loader, category=category, sort=sort,
            page=require_int(p.get("page", 0), "page", 0, 200), show_incompatible=p.get("show_incompatible") is True)

    @bridge
    def list_content_categories(self, kind):
        return self._game.content.categories(check_kind(kind))

    @bridge
    def list_content_versions(self, source, project_id, kind, mc_version="", loader="", all_versions=False):
        """Builds of one project, newest first, each marked for the instance's Minecraft version and loader."""
        loader = loader if isinstance(loader, str) else ""
        if loader and loader not in LOADERS:
            raise ValidationError(f"Unknown loader: {loader}")
        return self._game.content.versions(require_str(source, "source", max_len=16), project_id, check_kind(kind),
                                           _version({"v": mc_version}, "v"), loader, all_versions is True)

    @bridge
    def plan_content_install(self, instance_id, source, project_id, kind, version_id="", world=""):
        """What installing would do: the files, their dependencies, and anything that could go wrong."""
        return self._game.content.plan(*self._install_args(instance_id, source, project_id, kind, version_id, world))

    @bridge
    def install_content(self, instance_id, source, project_id, kind, version_id="", world="", force=False):
        """Download and install a project with its required dependencies. Runs as a task."""
        args = self._install_args(instance_id, source, project_id, kind, version_id, world)
        name = self._game.instances.get(args[0])["name"]
        content, force = self._game.content, force is True
        task = self._ctx.tasks.start(f"Adding to {name}", lambda t: content.install(*args, force, t))
        return task.to_dict()

    def _install_args(self, instance_id, source, project_id, kind, version_id, world):
        require_str(source, "source", max_len=16)
        if not isinstance(version_id, str) or not isinstance(world, str):
            raise ValidationError("version_id and world must be text")
        return (require_str(instance_id, "instance_id", max_len=64), source, project_id, check_kind(kind),
                version_id, world[:128])

    @bridge
    def list_installed_content(self, instance_id):
        instance_id = require_str(instance_id, "instance_id", max_len=64)
        self._game.instances.get(instance_id)
        return self._game.content.store.listing(instance_id)

    @bridge
    def list_instance_worlds(self, instance_id):
        instance_id = require_str(instance_id, "instance_id", max_len=64)
        self._game.instances.get(instance_id)
        return self._game.content.store.worlds(instance_id)

    @bridge
    def open_content_page(self, url, confirmed=False):
        """Open a page in the player's browser. Modrinth and CurseForge pages open at once; any other https address
        needs confirmed=true (error code confirm_required, details.host) and is only ever opened in the browser."""
        url = require_str(url, "url", max_len=500)
        if not page_host_ok(url):
            host = external_host(url)
            if confirmed is not True:
                raise ConfirmRequired(f"This opens {host} in your browser, a site VortexMC does not know.", details={"host": host})
        open_url(url)
        if not page_host_ok(url):
            self._game.audit.record("open_external_url", host=host)
        return True
