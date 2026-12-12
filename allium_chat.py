import json
import os
import re
import socket
import time
from pathlib import Path
import urllib.error
import urllib.request

try:
    from rich.console import Console
    from rich.markdown import Markdown
    console = Console()
    HAS_RICH = True
except ImportError:
    console = None
    HAS_RICH = False

def charger_reglages():
    """Lit les réglages de l'application (hors du dépôt). Aucune clé dans le code."""
    chemin = Path(os.environ.get("APPDATA", Path.home())) / "Allium" / "config.json"
    donnees = {}
    try:
        donnees = json.loads(chemin.read_text(encoding="utf-8"))
    except Exception:
        pass
    base = os.environ.get("GARLIC_BASE_URL") or donnees.get("base_url") or "http://127.0.0.1:8080/v1"
    cle = os.environ.get("GARLIC_API_KEY") or donnees.get("api_key") or ""
    return base, cle


BASE, KEY = charger_reglages()

# Modes disponibles. La clé sert dans les commandes (/m qwen, /m ternary).
MODELS = {
    "qwen": "Qwen3.5-9B",
    "ternary": "Ternary Bonsai 2.5 27B",
}
NOMS_COURTS = {
    "qwen": "Qwen",
    "ternary": "Ternary",
}
CURRENT = "qwen"
MODEL = MODELS[CURRENT]

messages = []


def demander(mode, historique, max_tokens=500, timeout=300):
    """Envoie une requête au serveur et renvoie (contenu, modèle utilisé)."""
    data = json.dumps({
        "model": mode,
        "messages": historique,
        "stream": False,
        "max_tokens": max_tokens,
    }).encode()

    req = urllib.request.Request(
        BASE + "/chat/completions",
        data=data,
        headers={
            "Content-Type": "application/json",
            "Authorization": f"Bearer {KEY}",
        },
        method="POST",
    )

    try:
        with urllib.request.urlopen(req, timeout=timeout) as reponse:
            data_resp = json.loads(reponse.read())
    except urllib.error.HTTPError as e:
        corps = e.read().decode("utf-8", errors="replace")
        try:
            info = json.loads(corps)
            message = info.get("error", {}).get("message", corps)
            code = info.get("error", {}).get("code")
            if code:
                message = f"{message} ({code})"
        except Exception:
            pass
        raise RuntimeError(f"HTTP {e.code} : {message}") from None
    except (urllib.error.URLError, TimeoutError, socket.timeout) as e:
        raise RuntimeError(f"connexion impossible ({e})") from None

    if "error" in data_resp:
        err = data_resp["error"]
        message = err.get("message", "erreur serveur")
        code = err.get("code")
        if code:
            message = f"{message} ({code})"
        raise RuntimeError(message)

    if not data_resp.get("choices"):
        raise RuntimeError("réponse inattendue du serveur")

    return data_resp["choices"][0]["message"]["content"], data_resp.get("model", mode)


def serveur_joignable():
    try:
        req = urllib.request.Request(
            BASE + "/models",
            headers={"Authorization": f"Bearer {KEY}"},
        )
        with urllib.request.urlopen(req, timeout=5) as reponse:
            json.loads(reponse.read())
        return True
    except Exception:
        return False


def preparer_mode(mode):
    """Force le chargement du modèle et attend qu'il soit prêt à répondre."""
    if not serveur_joignable():
        print("  Le serveur Allium n'est pas joignable.")
        return False

    limite = time.time() + 180  # le chargement du 27B peut prendre ~90 s
    derniere_affichage = 0

    while time.time() < limite:
        try:
            # Requête volontairement minimale : elle ne pollue pas l'historique.
            demander(mode, [{"role": "user", "content": "ping"}], max_tokens=64, timeout=30)
            return True
        except RuntimeError:
            if time.time() - derniere_affichage >= 20:
                print(f"  Chargement du modèle en cours... ({int(limite - time.time())} s)")
                derniere_affichage = time.time()
            time.sleep(5)

    print("  Délai dépassé : le modèle n'a pas pu être chargé.")
    return False


def choisir_mode(cle):
    global CURRENT, MODEL
    ancien = CURRENT
    CURRENT = cle
    MODEL = MODELS[cle]

    print(f"\nMode sélectionné : {MODEL}")
    if preparer_mode(MODEL):
        print("Modèle prêt.")
        return

    print(f"Impossible de charger {MODEL}. Retour à {MODELS[ancien]}.")
    CURRENT = ancien
    MODEL = MODELS[ancien]


print("Chat Allium - '/help' pour les commands, 'quit' pour sortir")
print(f"Modèle actuel : {MODEL}")
if not KEY:
    print("Aucune clé API. Renseigne-la dans l'application (Paramètres) ou avec GARLIC_API_KEY.")

while True:
    if HAS_RICH:
        console.print(f"[bold bright_green]Toi[/] [dim]({NOMS_COURTS[CURRENT]})[/] ", end="")
        user = input()
    else:
        user = input(f"Toi [{NOMS_COURTS[CURRENT]}] > ")

    texte = user.strip()
    if not texte:
        continue

    cmd = texte.lower()

    if cmd in ("quit", "exit", "q"):
        break

    if cmd == "/new":
        messages = []
        print("Nouvelle conversation.")
        continue

    if cmd == "/help":
        print("Commands : /m = basculer de modèle, /m qwen|ternary = choisir, /new = nouvelle conversation, quit = quitter")
        continue

    if cmd == "/m" or cmd.startswith("/m "):
        arg = cmd[3:].strip()
        if arg == "":
            cible = "ternary" if CURRENT == "qwen" else "qwen"
        elif arg in ("qwen", "qwen3.5-9b"):
            cible = "qwen"
        elif arg in ("ternary", "ternary bonsai 2.5 27b"):
            cible = "ternary"
        else:
            print("Usage : /m pour basculer, ou /m qwen|ternary pour choisir.")
            continue
        choisir_mode(cible)
        continue

    messages.append({"role": "user", "content": texte})

    try:
        reply, utilise = demander(MODEL, messages)
    except RuntimeError as e:
        messages.pop()  # on ne garde pas un message utilisateur sans réponse
        print(f"Erreur : {e}")
        continue

    if utilise != MODEL:
        print(f"(Le serveur a répondu avec : {utilise})")

    print()
    if HAS_RICH:
        console.print(f"[bold bright_blue]Allium[/] [dim]({utilise})[/]")
        console.print(Markdown(reply))
    else:
        print(f"Allium ({utilise}) :")
        print(re.sub(r"\*\*(.*?)\*\*", r"\1", reply))
    print()
    messages.append({"role": "assistant", "content": reply})