#!/usr/bin/env python3
"""Made-up data for the App Store pictures, on an empty development server (DEV_AUTH=1).

Usage: seed_store.py http://127.0.0.1:8098 (capture.sh runs it)
Everyone and everything here is invented; the people use the reserved `exemple.test` domain.
The viewer is Camille Durand (camille@exemple.test).
"""
import json
import sys
import time
import urllib.error
import urllib.request
import uuid

BASE = sys.argv[1].rstrip("/")

PEOPLE = {
    "camille": ("camille@exemple.test", "Camille Durand"),
    "maya": ("maya@exemple.test", "Maya Chen"),
    "leo": ("leo@exemple.test", "Léo Martin"),
    "ines": ("ines@exemple.test", "Inès Haddad"),
}


def call(method, path, body=None, token=None):
    headers = {"content-type": "application/json", "x-tracklet-web": "1",
               "idempotency-key": str(uuid.uuid4())}
    if token:
        headers["authorization"] = f"Bearer {token}"
    data = None if body is None else json.dumps(body).encode()
    req = urllib.request.Request(BASE + path, data=data, method=method, headers=headers)
    try:
        with urllib.request.urlopen(req) as r:
            text = r.read().decode()
            return json.loads(text) if text else None
    except urllib.error.HTTPError as e:
        sys.exit(f"{method} {path}: {e.code} {e.read().decode()[:400]}")


def spans(*parts):
    """Text and mentions: a part is a string, or ("@", person) for a mention."""
    out = []
    for part in parts:
        if isinstance(part, tuple):
            who = people[part[1]]
            out.append({"text": "@" + who["name"], "mention": "u:" + who["id"]})
        else:
            out.append({"text": part})
    return out


def comment(who, issue, *parts):
    body = {"lines": [{"kind": "paragraph", "spans": spans(*parts), "indent": 0}]}
    call("POST", f"/api/web/workspaces/{WS}/issues/{issue}/comments", body, people[who]["token"])
    time.sleep(1.2)


def v1(method, path, body, token):
    if body is not None:
        body = {**body, "workspace": WS}
    return call(method, "/api/v1" + path, body, token)


# People: signed in, in the workspace, named, with a token for the v1 API.
people = {}
for key, (email, name) in PEOPLE.items():
    s = call("POST", "/api/web/auth/dev", {"email": email, "device": "seed"})
    people[key] = {"token": s["token"], "id": s["account"]["id"], "name": name, "email": email}

cam = people["camille"]
ws = call("POST", "/workspaces", {"name": "Atelier Lune", "slug": "atelier-lune",
                                   "team_name": "Boutique", "team_key": "BTQ"}, cam["token"])
WS, TEAM = ws["id"], ws["team_id"]
for key in ("maya", "leo", "ines"):
    inv = call("POST", f"/workspaces/{WS}/invitations",
               {"email": people[key]["email"], "team_id": TEAM}, cam["token"])
    call("POST", "/invitations/accept", {"token": inv["token"]}, people[key]["token"])
for p in people.values():
    call("POST", f"/api/web/workspaces/{WS}/records",
         {"writes": [{"action": "update", "model": "user", "id": p["id"], "fields": {"name": p["name"]}}]},
         p["token"])
    p["pat"] = call("POST", f"/workspaces/{WS}/tokens", {"name": "seed"}, p["token"])["token"]

# A face each, chosen so that people look the same in every run of the pictures.
for key, character, face in (("camille", "cat", "smile"), ("maya", "blob", "happy"),
                             ("leo", "sprout", "wink"), ("ines", "peach", "owl")):
    call("POST", f"/api/web/workspaces/{WS}/records",
         {"writes": [{"action": "put", "model": "user_avatar",
                      "fields": {"user_id": people[key]["id"], "character": character, "face": face}}]},
         people[key]["token"])

agents = {}
for key, name in (("mobile", "Agent Mobile"), ("web", "Agent Web")):
    a = call("POST", f"/workspaces/{WS}/agents", {"name": name, "team_ids": [TEAM]}, cam["token"])
    agents[key] = {"id": a["agent_id"], "token": a["token"], "name": name}

v1("POST", "/labels/new", {"name": "Design", "color": "#d1578a"}, cam["pat"])
v1("POST", "/labels/new", {"name": "Bug", "color": "#d1453b"}, cam["pat"])
v1("POST", "/projects", {"name": "Paiement en un clic", "team": "BTQ", "status": "in_progress",
                         "icon": "rocket-launch",
                         "summary": "Payer sans quitter la page du panier."}, cam["pat"])

ISSUES = [
    # (creator, title, state, priority, labels, project, due, description)
    ("maya", "Afficher la date de livraison avant le paiement", "In Progress", 1, ["Design"],
     "Paiement en un clic", "2026-12-12",
     "Les clients abandonnent quand ils ne savent pas quand le colis arrivera.\n\n"
     "- [ ] Afficher la date sur la page du panier\n"
     "- [x] La reprendre sur la page de paiement\n"
     "- [ ] Gérer les boutiques qui expédient depuis deux entrepôts"),
    ("leo", "Le panier se vide après la connexion", "Todo", 1, ["Bug"], None, None,
     "Se connecter au moment de payer fait perdre les articles ajoutés avant."),
    ("maya", "Totaux illisibles en mode sombre", "Todo", 3, ["Design"], None, None,
     "Le récapitulatif de commande garde un gris trop clair sur fond sombre."),
    ("ines", "Modifier une adresse enregistrée", "In Progress", 3, [], None, None,
     "Aujourd'hui il faut la supprimer puis la saisir à nouveau."),
    ("leo", "Rédiger l'aide sur les retours", "Backlog", 4, [], None, None,
     "Délais, frais et étiquette de retour, en une page."),
    ("maya", "Inscription en trois champs", "Done", 4, ["Design"], None, None,
     "Nom, adresse e-mail, mot de passe : le reste attend la première commande."),
    ("camille", "Panier partagé entre appareils", "In Progress", 2, [], "Paiement en un clic", None,
     "Un panier commencé sur le téléphone se retrouve sur l'ordinateur."),
]
ids = {}
for n, (who, title, state, prio, labels, project, due, text) in enumerate(ISSUES, 1):
    body = {"team": "BTQ", "title": title, "state": state, "priority": prio, "labels": labels,
            "assignee_id": cam["id"], "description": text}
    if project:
        body["project"] = project
    if due:
        body["due_date"] = due
    made = v1("POST", "/issues", body, people[who]["pat"])
    ids[f"BTQ-{n}"] = made.get("id") or made["issue"]["id"]
    time.sleep(1.2)

# BTQ-1: a conversation, with the viewer mentioned.
comment("maya", ids["BTQ-1"], "Le transporteur donne maintenant une fourchette de dates. ",
        ("@", "camille"), " on affiche les deux bornes ?")
comment("leo", ids["BTQ-1"], "Testé avec les deux entrepôts : la date la plus tardive est la plus honnête.")
comment("camille", ids["BTQ-1"], "D'accord : j'affiche la plus tardive et j'explique pourquoi.")
comment("leo", ids["BTQ-2"], ("@", "camille"), " ça arrive aussi avec la connexion par lien, je joins une vidéo.")
comment("ines", ids["BTQ-4"], "Les maquettes du formulaire sont prêtes.")
comment("maya", ids["BTQ-3"], "Le contraste passe à 4,6:1 avec le gris du thème.")

# BTQ-7: handed to the agents; each works in its own branch and rewrites part of the spec.
issue7 = ids["BTQ-7"]
v1("PATCH", f"/issues/{issue7}", {"delegate_agent_id": agents["mobile"]["id"]}, cam["pat"])
time.sleep(1.2)
v1("PATCH", f"/issues/{issue7}", {"description":
    "Un panier commencé sur le téléphone se retrouve sur l'ordinateur.\n\n"
    "- Enregistré sur le compte dès le premier article."}, agents["web"]["token"])
time.sleep(1.2)
v1("PUT", f"/issues/{issue7}/branch", {"branch": "btq-7-web", "repository": "atelier-lune/boutique",
                                        "status": "committed"}, agents["web"]["token"])
v1("PATCH", f"/issues/{issue7}", {"description":
    "Un panier commencé sur le téléphone se retrouve sur l'ordinateur.\n\n"
    "- Enregistré sur le compte dès le premier article.\n"
    "- Hors ligne, les ajouts attendent le retour du réseau."}, agents["mobile"]["token"])
time.sleep(1.2)
v1("PUT", f"/issues/{issue7}/branch", {"branch": "btq-7-mobile", "repository": "atelier-lune/boutique",
                                        "status": "pushed"}, agents["mobile"]["token"])
v1("POST", f"/issues/{ids['BTQ-2']}/comments",
   {"body": "Reproduit : le panier invité n'est pas fusionné à la connexion. Correctif en cours."},
   agents["web"]["token"])

# One entry per issue, person and kind in the viewer's inbox: archive the repeats.
seen = set()
for item in call("GET", f"/api/web/workspaces/{WS}/inbox", token=cam["token"])["items"]:
    key = ((item.get("issue") or {}).get("id"), item["actor_id"], item["kind"])
    if key in seen:
        call("DELETE", f"/api/web/workspaces/{WS}/inbox/{item['id']}", token=cam["token"])
    seen.add(key)

print(json.dumps({"workspace": WS, "team": TEAM, "issues": ids,
                  "people": {k: p["id"] for k, p in people.items()}}, indent=1))
