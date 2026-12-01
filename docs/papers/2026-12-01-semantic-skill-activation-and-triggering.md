# Ricerca Paper: Attivazione Semantica Automatica di Skill e Tool tramite Intento e Prompt negli Agent Harness

**Data:** 2026-12-01  
**Copertura fonti:** `alphaxiv`, `openalex`, `huggingface` (Hugging Face Papers), `pwc` (Papers with Code) e `arxiv` interrogate con successo su 5 query senza errori; sulle letture estese (`--report`), `alphaxiv` ha restituito le sintesi complete di `2608.04828`, `2608.14036` e `2605.16508`, mentre non disponeva del report di `2605.18882` e `2610.14216` (recuperati tramite metadati e abstract ufficiali `arxiv`). `biorxiv` e `pubmed` disattivate per configurazione predefinita e non interrogate su alcun canale.

---

## Sintesi Architetturale dalla Letteratura (2025–2026)

La letteratura empirica 2026 conferma che il punto più fragile dei sistemi a skill basati su *progressive disclosure* non è la sola scelta interna dentro il router, ma il **Salto 1: decidere autonomamente di attivare (o non attivare) una skill dal solo prompt e dai metadati** esposti nell'harness. I risultati convergono su quattro evidenze nette:

1. **Trigger e Compliance sono colli di bottiglia indipendenti e harness-dipendenti:** l'accuratezza di attivazione decade logaritmicamente con la dimensione della libreria, sfociando in *zero-load* e cattura da parte di skill troppo astratte (*black-hole skills*).
2. **Attivare bene e sapersi astenere sono capacità divergenti:** esiste una correlazione negativa tra uso corretto *in-scope* ed evitamento *out-of-scope*; le skill apparentemente rilevanti ma non applicabili sono la prima causa di errori e costi superflui.
3. **Nei dialoghi lunghi il modello non dimentica, ma deriva:** quasi il 90% dei fallimenti multi-turno è *drift comportamentale* pur ricordando la regola; reminder **concisi e locali al turno** e ancoraggio esplicito dello stato attivo funzionano meglio di istruzioni lunghe in testa al system prompt.
4. **Le verifiche statiche non bastano:** gli scan sui file correlano quasi zero con l'uso reale ($\rho = 0.14$); servono eval multi-run che separino *vista*, *attivata*, *seguita* ed *evitata fuori scope*.

```mermaid
flowchart LR
    subgraph Jump1["Salto 1: Attivazione Automatica (Trigger / Abstain)"]
        U["Prompt utente + Contesto file"] --> Gate["Decisione implicita nell'harness"]
        Gate -->|"Under-triggering"| ZL["Zero-load / Fai a mano (Lost in Implicit Routing, Skill-Use)"]
        Gate -->|"Black-hole / Cue spurio"| OT["Over-triggering / Hijack (Scaling Laws, SkillApt, Spurious Tool Use)"]
        Gate -->|"Attivazione mirata"| J2["Salto 2: Selezione capability & intent"]
    end
    subgraph Drift["Multi-Turno & Esecuzione"]
        J2 --> Exec["Esecuzione guidata dal body"]
        Exec -->|"Senza stato/reminder"| SIC["State Integrity Collapse & Intent Drift (StateTrack, IntentFlux)"]
        Exec -->|"Reminder concisi + stato"| OK["Compliance & Boundary verificati (ToolPulse, OPRD, LSC)"]
    end
```

---

## 1. Under-Triggering, Zero-Load e Cattura "Black-Hole"

- **Skill-Use: Can LLMs Actually Use Skills in Agentic Harnesses?** — Han et al. (2026-08-05, ID: `2608.04828`, [HF Papers](https://huggingface.co/papers/2608.04828) · [alphaXiv](https://www.alphaxiv.org/abs/2608.04828))
  - **Metodo:** Benchmark sotto *progressive disclosure* (79 skill reali, 177 task eseguibili in Docker, 1.314 voci di rubrica) che separa **Trigger**, **Compliance** e **Boundary** (punteggio `SU` solo se la skill viene attivata), testato su 8 LLM in **Claude Code** e **Codex**.
  - **Risultato:** La configurazione migliore (GPT-5.5 su Claude Code) raggiunge solo **0.613 SU** (Compliance condizionata max **0.638**). Trigger e Compliance falliscono indipendentemente, le classifiche dei modelli cambiano da un harness all'altro, e aumentando le skill da 1 a 10 il calo deriva soprattutto da **"no skill call"** (mancata attivazione) piuttosto che dalla scelta della skill sbagliata.
- **The Scaling Laws of Skills in LLM Agent Systems** — Chen et al. (2026-05-15, ID: `2605.16508`, [arXiv](https://arxiv.org/abs/2605.16508) · [alphaXiv](https://www.alphaxiv.org/abs/2605.16508))
  - **Risultato:** Su 15 LLM di frontiera, 1.141 skill reali e oltre 3 milioni di decisioni, il routing decade logaritmicamente con la dimensione della libreria (`Acc(N) = a - b ln N`, $R^2 > 0.97$, circa **−3 pp** a ogni raddoppio). Gli errori evolvono in tre stadi: competizione locale nella banda di similarità `[0.55, 0.75)` → drift tra famiglie quando mancano ancore concrete nella query → **cattura da "black-hole skills"** (skill troppo astratte o generiche). Riscrivere i confini delle descrizioni (**+12.8%**) e rimuovere/restringere le skill astratte (**+4.9%**) alza il routing held-out dal **71.3% al 91.7%** e riduce l'hijack dal **22.4% al 4.1%**, migliorando anche i pass rate downstream (ClawBench **49.3% → 61.6%**, ClawMark **28.4% → 34.5%**).
- **Lost in Implicit Routing: How LLM Agents Fail to Load Relevant Skills at Scale** — Liu et al. (2026-10-13, ID: `2610.18522`, [PDF locale](pdfs/2610.18522-lost-in-implicit-routing.pdf) · [HF Papers](https://huggingface.co/papers/2610.18522))
  - **Risultato:** Con 1.000 skill irrilevanti la recall di caricamento crolla dal **73.6% al 27.4%** e lo **zero-load sale dal 9.3% al 51.6%**; chiedere nel prompt all'agente di pianificare l'uso delle skill resta comunque inferiore alla preselezione esplicita (**73.9%**).
- **Cortex: Measurement-Gated Evolution and Pruning of Coding-Agent Skills and Rules** — Giampieri (2026-10-09, ID: `2610.14216`, [arXiv](https://arxiv.org/abs/2610.14216))
  - **Risultato:** Studio empirico su Claude Code: le **regole caricate automaticamente quando l'agente tocca file corrispondenti** fanno quasi tutto il lavoro; le skill aiutano solo quando proposte insieme ai file toccati dal task, mentre quelle offerte a ogni turno vengono aperte raramente.
- **Demystifying Agent Skills: Why They Work—Until They Don't** — Jiang et al. (2026-08-14, ID: `2608.14036`, [arXiv](https://arxiv.org/abs/2608.14036) · [alphaXiv](https://www.alphaxiv.org/abs/2608.14036))
  - **Risultato:** Su 8.135 trial normalizzati, le skill funzionano soprattutto come **ancore procedurali** (65.7% vs 4.5% di iniezione di fatti) e battono la Workflow Memory di **+6.06 pp**, ma al crescere del pool da 5 a 100 la precisione d'uso reale scende dal **29.6% al 3.3%**, e l'applicazione errata o ignorata compare nel **10.0%** delle run con skill.

---

## 2. Over-Triggering, Falsi Positivi e Danno da Skill Non Applicabili

- **Correlazione negativa tra uso in-scope ed evitamento out-of-scope (`Skill-Use`)** — Han et al. (`2608.04828`)
  - I modelli più bravi a seguire una skill pertinente sono spesso peggiori nell'astenersi quando il tema è affine ma la procedura non serve; inoltre, sotto una soglia di qualità (`SU < ~0.5`), un uso parziale o sbagliato della skill può peggiorare il completamento rispetto al baseline senza skill.
- **Towards Strategy-Level RSI for Skill-Augmented Agents (`SkillApt`)** — (2026-09-22, ID: `2609.26863`, [alphaXiv](https://www.alphaxiv.org/abs/2609.26863))
  - **Risultato:** *Rilevanza semantica ≠ applicabilità nello stato corrente.* Su 20 skill e 160 stati held-out, un controller LLM zero-shot carica skill nel **98.8%** degli stati; `SkillApt`, stimando l'utilità marginale da coppie eseguite *con/senza* skill, raggiunge lo stesso successo (**91.3%**) attivando skill solo nel **26.3%** degli stati.
- **Agent Skills Can Be Harmful: An Empirical Study of Skill-Induced Failures in LLM Agents** — Dong et al. (2026-08-12, ID: `2608.11888`, [HF Papers](https://huggingface.co/papers/2608.11888))
  - **Risultato:** Analisi differenziale su SkillsBench e SWE-Skills-Bench (307 fallimenti indotti: 125 funzionali, 182 regressioni di efficienza): i guasti funzionali non vengono da skill palesemente fuori tema, ma da skill **apparentemente rilevanti** che trasformano checklist di verifica (67 casi) e pipeline pesanti (30 casi) in lavoro obbligatorio non richiesto.
- **LLM Agents Already Know When to Call Tools — Even Without Reasoning (`When2Tool`)** — Sun et al. (2026-05-10, ID: `2605.09252`, [HF Papers](https://huggingface.co/papers/2605.09252)) & **To Call or Not to Call: Diagnosing Intrinsic Over-Calling Bias** — Shi et al. (2026-05-16, ID: `2605.18882`, [arXiv](https://arxiv.org/abs/2605.18882))
  - **Risultato:** I modelli presentano un bias intrinseco verso l'invocazione (*Intrinsic Bias Hypothesis*), mentre scoraggiare le chiamate solo via prompt sopprime anche le chiamate necessarie. Tuttavia la necessità del tool è già decodificabile linearmente dagli stati pre-generazione con **AUROC 0.89–0.96** (`Probe&Prefill` taglia le chiamate del **−48%** perdendo solo l'1.7% di accuratezza).
- **How Do Agentic LLMs Decide to Call Tools? A Tool-Call Vector Shaped by Suppression** — (2026-10-07, ID: `2610.09624`, [alphaXiv](https://www.alphaxiv.org/abs/2610.09624))
  - **Risultato:** Lo scaffold di prompt imposta un *prior* di invocazione di default; i verbi di analisi (es. *discuss*) sopprimono quel prior tramite feature interne di non-necessità, mentre i verbi di esecuzione (es. *write*) lo lasciano attivo (replicato su 7 modelli di 3 famiglie).
- **Spurious Tool Use: When RL Agents Learn the Wrong Reason to Act** — Yang et al. (2026-09-14, ID: `2609.16268`, [HF Papers](https://huggingface.co/papers/2609.16268))
  - **Risultato:** Segnali superficiali nel prompt correlati a un tool alzano le invocazioni spurie fino al **+39%** quando il tool non serve; l'allineamento semantico fra parole del prompt e metadati amplifica l'effetto.

---

## 3. Decadimento Multi-Turno, Drift d'Intento e Reminder Locali

- **When LLMs Forget What They Believe: Characterizing State Integrity Collapse (`StateTrack-Bench`)** — (2026-10-22, ID: `2610.31314`, [alphaXiv](https://www.alphaxiv.org/abs/2610.31314))
  - **Risultato:** Nei dialoghi lunghi (fino a 50 turni), l'**88.6%** dei fallimenti di aderenza (84.4% escludendo il modello più fragile) è **drift comportamentale**, non oblio: il modello sa ancora ripetere il vincolo se interrogato, ma smette di applicarlo. Lo *Structured State Anchoring* recupera fino a **+24.4 punti** sui vincoli immutabili.
- **Beyond Clumsy Agentic Tool Calling: How Cueing and Spotting Make the Difference (`ToolPulse`)** — (2026-11-14, ID: `2611.19275`, [alphaXiv](https://www.alphaxiv.org/abs/2611.19275))
  - **Risultato:** Su 1.350 traiettorie SWE-agent (90 task), un middleware che intercetta la chiamata prima del dispatch o ispeziona il feedback genera correzioni sostanziali nel **61.6–90.9%** dei trigger validi. **I reminder verbali concisi battono i consigli lunghi ed elaborati**, che possono risultare meno efficaci.
- **OPRD: On-Policy Reminder Distillation for Long-Horizon Coding Agents** — Luo et al. (2026-10-15, ID: `2610.21496`, [DOI/arXiv](https://doi.org/10.48550/arxiv.2610.21496))
  - **Risultato:** Gli agenti falliscono spesso pur avendo già l'informazione nel contesto. Separare **Global Reminder** (guida di traiettoria) e **Turn-local Reminder** (applicato solo alla decisione immediatamente successiva) alza il pass rate medio di **+11.3 punti** su SWE-bench e dimezza gli eventi d'errore (**446 → 222, −50.2%**).
- **When Users Change Their Minds: Measuring and Repairing Intent Drift (`IntentFlux` / `StateForge`)** — Zhang et al. (2026-09-26, ID: `2609.32520`, [arXiv](https://arxiv.org/abs/2609.32520))
  - **Risultato:** Su 627 dialoghi con cambi di intento, gli intenti superati continuano a influenzare risposte e tool call facendo scendere il punteggio da **0.476 a 0.384**; mantenere esplicitamente lo stato attivo dei requisiti prima della generazione (`StateForge`) recupera **+10 pp** (**0.367 → 0.467**).

---

## 4. Valutazione del Trigger, Progettazione delle Descrizioni e Prospettive di Routing

- **Layered Skill Coverage: Telling "Never Saw It" Apart from "Saw It and Ignored It"** — (2026-11-24, ID: `2611.layered-skill-coverage-agent-evaluation`, [alphaXiv](https://www.alphaxiv.org/abs/2611.layered-skill-coverage-agent-evaluation))
  - **Risultato:** Divide la copertura in 3 stadi misurati separatamente — **`instantiated` → `retrieved` → `complied`** — su subagent Claude Code (da 6 a 25 skill). Passare da 6 a 25 skill fa perdere **−11.7 punti di compliance** per diluizione cross-skill; inoltre le istruzioni che vanno contro un default di pretraining oscillano molto tra un run e l'altro, quindi **un singolo campione di eval non è affidabile**.
- **Evaluating Skills, Not Just Agents: Agentic Continuous Evaluation of Skills (`ACES`)** — Kevin et al. (2026-08-20, ID: `2608.20614`, [DOI/arXiv](https://doi.org/10.48550/arxiv.2608.20614))
  - **Risultato:** Su 145 skill reali e 947 casi paired live (*con* vs *senza* skill) su 4 harness, gli scan statici sui file correlano pochissimo con il comportamento a runtime (**Spearman $\rho = 0.14$**). Lo *Skill Lift* medio composito è **+0.2134** (positivo nel 72.8% dei casi), con i guadagni più forti proprio in discovery, routing e workflow following.
- **Imagine Before Acting: Prospective Skill Identification (`SkillDreamer`)** — Liu et al. (2026-08-28, ID: `2609.01642`, [DOI/arXiv](https://doi.org/10.48550/arxiv.2609.01642))
  - **Risultato:** Identifica il **Task–Skill Misalignment (TSM)**: le richieste utente esprimono *obiettivi*, mentre i documenti skill descrivono *procedure e capacità*. Inferire prima le capacità richieste e rivalutarle mentre emergono sotto-task durante l'esecuzione riduce le mancate attivazioni.
- **SkillReducer: Optimizing LLM Agent Skills for Token Efficiency** — Gao et al. (2026-03-31, ID: `2603.29919`, [HF Papers](https://huggingface.co/papers/2603.29919)) & **SkillJuror** — Chen et al. (2026-06-10, ID: `2606.11543`, [HF Papers](https://huggingface.co/papers/2606.11543))
  - **Risultato:** Su 55.315 skill pubbliche, il **26.4%** manca del tutto di descrizione di routing e oltre il **60%** del body non è azionabile; comprimere descrizioni (**−48%**) e body (**−39%**) migliora la qualità (**+2.8%**). `SkillJuror` mostra che la *progressive disclosure* triplica l'uso effettivo delle risorse di supporto (1.33 → 3.92 eventi utili) e alza i pass (+4.1%), ma è più debole quando servono soglie numeriche esatte o convenzioni rigide di output.
- **The Router Within: Eliciting Native Skill Routing from a Frozen LLM (`Gavel`)** — Chen et al. (2026-09-14, ID: `2609.15982`, [arXiv](https://arxiv.org/abs/2609.15982))
  - **Risultato (prospettiva open-weight):** Il segnale di routing esiste già negli stati intermedi di un LLM congelato: `Gavel` lo legge con due mappe lineari senza mettere testi di skill nel contesto, superando *progressive disclosure* e *retrieve-and-rerank* fino a **+13.4 pp** su task scritti e **+21.9 pp** quando il bisogno della skill emerge a metà rollout.

---

## 5. Implicazioni Dirette e 4 Interventi Concreti per Muro

| # | Intervento su Muro | File coinvolti | Evidenza dai paper |
| --- | --- | --- | --- |
| **1** | **Eval di attivazione sul Salto 1 (multi-run, 3 stadi + casi *out-of-scope*):** affiancare agli eval interni del router una suite che invii prompt naturali vedendo solo `Muro system` + lista skill, misurando separatamente `triggered`, `complied` e `out-of-scope avoidance` su più run. | [`muro/evals.py`](../../muro/evals.py), [`muro/simulate.py`](../../muro/simulate.py) | *Skill-Use* (`2608.04828`), *Layered Skill Coverage* (`2611.layered-skill-coverage`), *ACES* (`2608.20614`: $\rho=0.14$ scan statico vs runtime), *SkillApt* (`2609.26863`) |
| **2** | **Audit anti-"black-hole" su skill ombrello e `entries.json`:** verificare in armonizzazione e review che lo skill ombrello `<slug>` e le entry di discovery non abbiano descrizioni astratte/pigliatutto che assorbono query vaghe o diluiscono la banda di competizione `[0.55, 0.75)`, ancorandole agli obiettivi concreti dell'utente. | [`prompts/harmonizer.md`](../../prompts/harmonizer.md), [`prompts/review.md`](../../prompts/review.md), [`muro/adapters.py`](../../muro/adapters.py) | *Scaling Laws of Skills* (`2605.16508`: +12.8% confini, +4.9% rimozione astratte, hijack 22.4% → 4.1%), *SkillDreamer* (`2609.01642`), *SkillReducer* (`2603.29919`) |
| **3** | **Reminder corto turn-local e ancoraggio a stato/file:** sugli host che espongono hook pre-turno o regole scoped su file, valutare un promemoria conciso locale al turno (invece di gonfiare il system prompt iniziale) e preservare l'ancoraggio esplicito dello stato attivo nei follow-up. | [`muro/system_section.py`](../../muro/system_section.py), [`muro/adapters.py`](../../muro/adapters.py), [`muro/antigravity_adapter.py`](../../muro/antigravity_adapter.py) | *Cortex* (`2610.14216`), *StateTrack-Bench* (`2610.31314`: 88.6% drift, +24.4 pt anchoring), *ToolPulse* (`2611.19275`: reminder brevi > lunghi), *OPRD* (`2610.21496`), *IntentFlux* (`2609.32520`) |
| **4** | **Avviso di budget/superficie skill per harness nel sync:** estendere i warning di overlap nel registry per segnalare quando un harness supera una soglia elevata di skill/entry attive contemporaneamente, vista la perdita logaritmica di attivazione e compliance cross-skill. | [`crates/muro-registry/src/service.rs`](../../crates/muro-registry/src/service.rs) | *Scaling Laws of Skills* (`2605.16508`: ~−3 pp/raddoppio), *Layered Skill Coverage* (`2611.layered-skill-coverage`: 6→25 skill = −11.7 pp), *Lost in Implicit Routing* (`2610.18522`) |
