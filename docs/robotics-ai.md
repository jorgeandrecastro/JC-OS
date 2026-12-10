# Direction: Robotics + Edge AI

Objectif: battre Linux là où il est faible pour la robotique/IA embarquée (x86 industriel).

## Pourquoi un tiny kernel gagne ici

- **Latence déterministe**: pas de scheduler généraliste, pas de bruit de fond.
- **Jitter borné**: boucle de contrôle à tick fixe, deadlines explicites.
- **Empreinte/boot**: image minuscule, démarrage quasi instantané.
- **Surface d'attaque réduite**: pas de pile userland/générique inutile.
- **Pipeline unique**: capteur -> inférence -> action dans le même runtime, sans copies inutiles.

Linux reste meilleur pour écosystème drivers/GPU/réseau/compatibilité. JC-OS vise le créneau "contrôleur déterministe".

## Cible (niche)

Contrôleur robotique x86 (PC industriel / SBC) avec:
- boucle contrôle 1 kHz (ou configurable),
- I/O série/GPIO/PWM,
- inférence tinyML int8 locale,
- fail-safe matériel/logiciel.

## Roadmap technique

### M1 — Déterminisme (base)
- Timer haute résolution (APIC timer / HPET, fallback PIT).
- Scheduler préemptif: priorités + budgets temps + deadlines.
- Mesure de latence/jitter (`sys_time`, trace IRQ, stats).
- Watchdog + état sûr (safe stop).

### M2 — I/O robotique
- UART driver async (capteurs/ESC), buffers ring zero-copy.
- IPC pub/sub lock-free (topics capteurs/commandes).
- Abstraction actuateurs (PWM/GPIO selon plateforme).
- Boucle de contrôle temps-réel de référence (PID).

### M3 — IA embarquée
- Runtime tinyML int8 (matmul, dense/conv1d, activations).
- Chargement modèle depuis FS, exécution budgetée par scheduler.
- Pipeline démo: capteur -> inférence -> commande, avec métriques p99.
- Limites mémoire/temps par tâche (isolation simple).

## Métriques de succès

- Jitter boucle de contrôle p99 < cible (ex: 100 µs à 1 kHz).
- Boot -> boucle active < 1 s.
- Binaire kernel minimal, RAM fixe maîtrisée.
- Aucune allocation non bornée dans le chemin temps-réel.
