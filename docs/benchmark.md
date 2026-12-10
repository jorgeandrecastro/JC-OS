# Benchmark: JC-OS vs Linux (robotique + IA déterministe)

## But

Prouver la niche où JC-OS peut battre Linux: **contrôleur robotique x86 déterministe** (boucle 1 kHz, senseur -> tinyML int8 -> PID -> action), pas un OS généraliste.

## Ce qu'on compare

| Axe | JC-OS | Linux standard | Linux PREEMPT_RT |
|---|---|---|---|
| Cible | contrôleur RT minimal | généraliste | généraliste RT |
| Boot -> prêt | très court (visée <1s) | secondes/minutes | secondes/minutes |
| Image | **1.3M** bootimage (debug build) | dizaines/centaines MB+ | idem |
| Jitter de boucle | borné par design, mesuré en noyau | variable (scheduler/bruit) | réduit mais OS complet |
| Chemin RT | unique, borné, sans alloc | noyau+userland+services | idem |
| Userland | Ring3 isolé (non-RT), crash != perte boucle | process standard | process standard |
| Drivers/écosystème | minimal | complet | complet |
| Sécurité maturité | surface réduite, projet jeune | mature | mature |

## Pourquoi le "capteur" n'est qu'un exemple

Le capteur de démo représente n'importe quelle entrée. Le standard visé:
`UART/SPI/I2C/CAN/ADC/GPIO/encodeur -> IPC borné -> tinyML int8 -> PID/contrôle -> PWM/CAN/GPIO/UART -> watchdog/safe-state`.

La valeur: **contrat déterministe + petit + auditable**, pas le type d'entrée.

## Rôle du userland (important)

- **RT (noyau/tâche bornée)**: I/O, inférence, contrôle, actuation, watchdog. Aucun alloc/blocage.
- **Userland Ring3 (non-RT)**: mission/logique, télémétrie, calibration, UI, chargement modèle/config, diagnostics. Isolé: s'il plante, la boucle RT continue.

## Métriques

- Boot -> boucle active (ms)
- Taille bootimage / RAM
- Jitter tick p50/p95/p99/max (µs), overruns
- `loop_us` sense->infer->PID->act min/avg/max (p99 à ajouter)
- Latence commande IPC/UART (µs)
- Stabilité sous charge (CPU/IO)

## Protocole JC-OS (reproductible)

```bash
cargo +nightly-2023-08-01 bootimage
qemu-system-x86_64 -drive format=raw,file=target/x86_64-jc-os/debug/bootimage-jc-os.bin -serial stdio
# login: andre / admin123
rt
control 1000
control 1000
control 1000
control start 3000 ipc
inject 120
control status
act
ml status
```

Noter par run: `ticks, target_us, overruns, jitter min/avg/max, loop_us min/avg/max, infer_ops`. Capturer la sortie série et calculer p50/p95/p99/max hors-ligne (N>=30).

## Protocole Linux (comparaison équitable)

Sur la même machine (et aussi en QEMU pour référence), avec la même charge:

1. Programme C userland: boucle `clock_nanosleep` 1 kHz, même modèle int8/PID, mesure `CLOCK_MONOTONIC` delta/temps de boucle.
2. `cyclictest` (Linux standard puis PREEMPT_RT), ex: `cyclictest -m -Sp99 -i1000 -l100000`.
3. Répéter sous charge (`stress-ng`) et sans charge.
4. Rapporter p50/p95/p99/max, overruns/deadlines manquées.

## Résultats (à remplir)

| Métrique | JC-OS (QEMU) | JC-OS (bare metal) | Linux std | Linux PREEMPT_RT |
|---|---:|---:|---:|---:|
| Boot -> ready | à mesurer | à mesurer | - | - |
| Image size | 1.3M | 1.3M | - | - |
| Tick rate | 1000 Hz | 1000 Hz | 1000 Hz | 1000 Hz |
| Jitter p50/p95/p99/max (µs) | à mesurer | à mesurer | à mesurer | à mesurer |
| loop_us p99/max (µs) | à mesurer | à mesurer | à mesurer | à mesurer |
| Overruns / 10k ticks | à mesurer | à mesurer | à mesurer | à mesurer |

> Note: QEMU mesure la faisabilité/ordre de grandeur, pas une garantie temps-réel dure. La preuve finale = bare metal + protocole identique.

## Limites actuelles

- Pas SMP/RT préemptif complet, pas d'isolation mémoire forte des tâches RT.
- Drivers industriels incomplets (pas SPI/I2C/CAN/PWM réels encore).
- `control` bloquant mesure une démo; la tâche fond coopère avec l'executor.
- TSC calibré via PIT; pas encore HPET/APIC timer deadline.
- Pas de certification safety.

## Critère de succès (quand on peut dire "on bat Linux")

Sur même x86 bare metal, en charge:
- p99/max jitter boucle < Linux standard, compétitif avec PREEMPT_RT.
- boot->ready et footprint largement inférieurs.
- 0 overrun sur la fenêtre cible, watchdog safe-stop prouvé.
- même pipeline senseur->tinyML->PID->action.
