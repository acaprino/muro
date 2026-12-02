# Ricerca Paper: Armonizzazione di Skill/Plugin, Ottimizzazione del Catalogo e Routing Semantico per Intent negli Agent Harness

**Data:** 2026-12-01  
**Copertura fonti:** `alphaxiv`, `openalex`, `huggingface` (Hugging Face Papers), `pwc` (Papers with Code) interrogate con successo; `arxiv` (API di ricerca diretta `export.arxiv.org`) in timeout durante la query ma tutti i PDF Open Access scaricati in locale sotto `pdfs/` (ignorati da Git tramite [`.gitignore`](.gitignore)); `biorxiv` e `pubmed` disattivate per configurazione predefinita e non interrogate.

---

## Sintesi Architetturale dalla Letteratura (2024–2026)

La letteratura 2024–2026 su `SKILL.md`, Model Context Protocol (MCP) e agent harness (Claude Code, Codex CLI, OpenCode, ecc.) converge su un risultato empirico netto: **montare più plugin o skill grezzi in un harness degrada accuratezza, KV-cache e tasso di attivazione**, a causa di *interferenza semantica*, *arbitrato silenzioso dei conflitti* e *collasso del routing implicito*. I sistemi più efficaci separano **compilazione offline** (armonizzazione tipizzata, verifica comportamentale, sintesi contrastiva dei metadati) e **orchestrazione runtime esplicita** (preselezione semantica prima dell'esecuzione, composizione congiunta orientata ai flussi produttore→consumatore, *progressive disclosure* che preserva il prefisso di cache).

```mermaid
flowchart LR
    subgraph Offline["1. Compilazione & Armonizzazione Offline"]
        A["Fonti eterogenee (SKILL.md, Plugin, MCP)"] --> B["Risoluzione Conflitti Tipizzata (SkillFusion, HBT)"]
        B --> C["Validazione Comportamentale & Portabilità (SkillCommit, Skill Transfer)"]
        C --> D["Metadati Contrastivi & Diagnosi Cluster Confondibili (Skill++, Cartograph/Rift)"]
    end
    subgraph Catalog["2. Catalogo & Consegna nell'Harness"]
        D --> E["Tassonomia Gerarchica + Campi Tipizzati (MCPacific, SYNAPSE1)"]
        E --> F["Prefisso Statico Cache-Safe + Lazy Loading O(k) (CacheRouter, Tool Attention)"]
    end
    subgraph Runtime["3. Routing Semantico & per Intent"]
        F --> G["Preselezione Esplicita vs Implicit Collapse (Lost in Implicit Routing)"]
        G --> H["Decomposizione Catalog-Aware & Set Compatibile (SkillWeaver, R3-Skill, DSR)"]
        H --> I["Sequenza Produttore-Consumatore (SkillComposer, State-Path Menus)"]
    end
```

---

## 1. Armonizzazione, Merge e Risoluzione dei Conflitti tra Skill e Plugin

### 1.1 Compilazione offline di skill indipendenti e gestione dei conflitti
- **SkillFusion: Towards Reliable Multi-Skill Composition for LLM Agents** — Huang et al. (2026-10-11, ID: `2610.15481`, [PDF locale](pdfs/2610.15481-skillfusion.pdf) · [online](https://huggingface.co/papers/2610.15481))
  - **Problema:** Skill scritte indipendentemente introducono requisiti incompatibili, preferenze concorrenti e istruzioni ridondanti quando caricate insieme.
  - **Metodo:** Compilatore offline che estrae vincoli tipizzati e dotati di scope collegati alle direttive sorgente; usa un *type-scope gate* con fallback selettivo, un classificatore di interazione e un **verificatore avversariale** sui casi incerti. Risolve i conflitti *hard* tramite routing condizionale o priorità esplicite, i conflitti *soft* tramite astrazione verificata e le ridondanze per deduplicazione, generando check legati alle fonti e nuovi metadati di scoperta, preservando script e risorse.
  - **Risultato:** Oltre **2.5×** di *Success rate* rispetto al caricamento congiunto non riconciliato sulle configurazioni più ampie, trasferibile su tre modelli esecutori.
- **Learning When Skills Work: Boundary-Aware Composition for LLM Agents (HBT)** — (2026-11-26, ID: `2611.36142`, [PDF locale](pdfs/2611.36142-hbt-boundary-aware-composition.pdf) · [online](https://www.alphaxiv.org/abs/2611.36142))
  - **Metodo:** *History-Based Behavior Transfer* sceglie una skill strutturale base, isola le differenze comportamentali delle altre, confronta guadagni e regressioni storiche e inferisce coppie esplicite **`condizione → comportamento`** per l'attivazione selettiva, superando conflitti d'istruzione e mismatch di granularità.
- **SkillCommit: Evolving Agent Skills through Behaviorally Validated Scope Expansion** — (2026-08-15, ID: `2608.15165`, [PDF locale](pdfs/2608.15165-skillcommit.pdf) · [online](https://www.alphaxiv.org/abs/2608.15165))
  - **Risultato:** Consolidare skill solo per similarità semantica fonde strategie superficialmente simili ma comportamentalmente incompatibili; `SkillCommit` ammette il merge solo dopo verifica del meccanismo sottostante e replay cross-istanza.
- **SkillGLoW: Procedural-Family Skill Consolidation for Self-Improving Agents on Long-Horizon Task Streams** — Yan et al. (2026-09-02, ID: `2609.02217`, [PDF locale](pdfs/2609.02217-skillglow.pdf) · [online](https://doi.org/10.48550/arxiv.2609.02217))
  - **Risultato:** Un singolo documento globale collassa in disciplina generica; un pool piatto esplode in voci legate alla singola istanza. L'unità efficace di riuso è la **famiglia procedurale** con *commit gate* empirico (**3.6×** più compatto, **+17.2 / +18.0 punti**).
- **SkillComposer: Learning to Evolve Agent Skills for Specification and Generalization** — Zhang et al. (2026-06-04, ID: `2606.06079`, [PDF locale](pdfs/2606.06079-skillcomposer-evolve.pdf) · [online](https://huggingface.co/papers/2606.06079))
  - Scompone la costruzione della libreria in tre operazioni ortogonali (`create`, `improve`, `merge`), mostrando che `merge` e `improve` agiscono su dimensioni di qualità indipendenti.

### 1.2 Perché l'armonizzazione esplicita è obbligatoria: "Silent Adjudication" e gerarchie d'istruzione
- **Navigating Epistemic Parity in LLM Agents: Cross-Source Conflict Resolution Between Memory and Procedural Skills** — (2026-10-23, ID: `2610.33128`, [PDF locale](pdfs/2610.33128-epistemic-parity-conflict.pdf) · [online](https://www.alphaxiv.org/abs/2610.33128))
  - Quando moduli procedurali (`SKILL.md`) e altre fonti contestuali coesistono senza precedenza risolta (*epistemic parity*), su 1.383 run l'**89% di tutte le risposte** (e il **98.8%** delle run con tool call) effettua **silent adjudication** (arbitrato silenzioso senza dichiarare il conflitto), guidato dalla posizione dei token più che dalla semantica; anche una direttiva esplicita di precedenza lascia il 3–10% di non-conformità residua.
- **Position, Role or Label? A Controlled Study of Instruction Conflicts in LLM Agents (WhoWins)** — (2026-10-23, ID: `2610.33201`, [PDF locale](pdfs/2610.33201-whowins-instruction-conflicts.pdf) · [online](https://www.alphaxiv.org/abs/2610.33201))
  - Studio su 1.887.356 risposte e 14 modelli: dentro uno stesso messaggio la prima istruzione vince nel 72.4–94.7% dei casi, ma tra messaggi distinti una policy nel canale `system`/`developer` perde la maggioranza dei conflitti contro righe successive in intere famiglie di modelli (es. Qwen), e solo ≤2.92% segnala il conflitto.
- **Silent Arbitration: How Large Language Models Resolve Co-Authoritative Conflicting Instructions** — (2026-11-20, ID: `2611.27444`, [PDF locale](pdfs/2611.27444-silent-arbitration.pdf) · [online](https://www.alphaxiv.org/abs/2611.27444)) & **Many-Tier Instruction Hierarchy in LLM Agents (ManyIH)** — Zhang et al. (2026-04-10, ID: `2604.09443`, [PDF locale](pdfs/2604.09443-many-tier-instruction-hierarchy.pdf) · [online](https://huggingface.co/papers/2604.09443))
  - I modelli riconoscono l'incompatibilità nel 72% dei controlli diretti ma la dichiarano solo nel 22% delle risposte operative; con fino a 12 livelli di privilegio agentico, anche i modelli di frontiera scendono a ~40% di accuratezza.
- **LatticeMind: A Conflict-Aware Memory Primitive** — Zhou et al. (2026-08-08, ID: `2608.08236`, [PDF locale](pdfs/2608.08236-latticemind.pdf) · [online](https://huggingface.co/papers/2608.08236))
  - Riconciliare le contraddizioni *al momento della scrittura* (controllo simbolico economico + riconciliazione LLM sui soli conflitti semantici aperti, mantenendo lo stato di sostituzione) porta l'accuratezza da 0.61 a **0.97** su ConflictBank.

### 1.3 Portabilità cross-model, cross-harness e consolidamento di ecosistema
- **Skill Transfer: Adapting Agent Skills from Strong to Weak Agents** — Lan et al. (2026-09-17, ID: `2611.18624`, [PDF locale](pdfs/2611.18624-skill-transfer.pdf) · [online](https://doi.org/10.48550/arxiv.2611.18624))
  - Le skill scritte su modelli di frontiera lasciano impliciti passaggi procedurali che modelli più piccoli omettono. Confrontando i grafi di esecuzione (*Graph Edit Distance*), un ciclo diagnosi-patch esplicita i passaggi mancanti migliorando entrambi i modelli.
- **SkillsBench: Benchmarking How Well Agent Skills Work Across Diverse Tasks** — Li et al. (2026-02-13, ID: `2602.12670`, [PDF locale](pdfs/2602.12670-skillsbench.pdf) · [online](https://doi.org/10.48550/arxiv.2602.12670))
  - Su 87 task e 18 coppie modello-harness, skill curate alzano il pass rate medio dal 33.9% al **50.5% (+16.6 pp)**; **pacchetti focalizzati con al massimo 3 moduli battono bundle monolitici o esaustivi**.
- **SkillCorpus** — Wang et al. (2026-07-17, ID: `2607.15557`, [PDF locale](pdfs/2607.15557-skillcorpus.pdf) · [online](https://doi.org/10.48550/arxiv.2607.15557)) & **SkillCenter** — (2026-07-08, ID: `2607.07676`, [PDF locale](pdfs/2607.07676-skillcenter.pdf) · [online](https://www.alphaxiv.org/abs/2607.07676))
  - `SkillCorpus` filtra ~821k skill pubbliche in 96.401 skill valutate su utilità, robustezza e sicurezza (+7.5 pp su SkillsBench), mostrando due limiti strutturali: *coverage boundary* e *harness boundary*. `SkillCenter` introduce un gate di *source-grounding* citazione per citazione.
- **Tassonomie di riferimento sul ciclo di vita:**
  - **Dynamic Agent Skills: A Lifecycle Survey** — Li (2026-07-01, ID: `2607.10113`, [PDF locale](pdfs/2607.10113-dynamic-agent-skills-survey.pdf) · [online](https://doi.org/10.48550/arxiv.2607.10113)): audit di 124 paper (2023–2026), architettura a 8 stadi e 10 operatori di libreria.
  - **SoK: Agentic Skills -- Beyond Tool Use in LLM Agents** — Jiang et al. (2026-02-24, ID: `2602.20867`, [PDF locale](pdfs/2602.20867-sok-agentic-skills.pdf) · [online](https://doi.org/10.48550/arxiv.2602.20867)): 7 design pattern di packaging/esecuzione e analisi sicurezza supply-chain.
  - **A Comprehensive Survey on Agent Skills** — Zhou et al. (2026-05-08, ID: `2605.07358`, [PDF locale](pdfs/2605.07358-survey-agent-skills.pdf) · [online](https://doi.org/10.48550/arxiv.2605.07358)), **SkillPyramid** — Xiong et al. (EMNLP 2026, [PDF locale](pdfs/2026.emnlp-main.1177-skillpyramid.pdf) · [online](https://doi.org/10.18653/2026.emnlp-main.1177)), **SkillX** — Wang et al. (2026-04-06, [PDF locale](pdfs/2604.04804-skillx.pdf) · [online](https://doi.org/10.48550/arxiv.2604.04804)) e **SELM** — (2026-10-17, [PDF locale](pdfs/2610.24630-selm.pdf) · [online](https://www.alphaxiv.org/abs/2610.24630)).

---

## 2. Ottimizzazione del Catalogo, Progressive Disclosure e Descrizioni

### 2.1 Raffinamento contrastivo delle descrizioni e "smells" di documentazione
- **Skill++: Towards Lifelong Agents via Routing-Aware Skill Refinement** — (2026-10-31, ID: `2611.00544`, [PDF locale](pdfs/2611.00544-skill-plusplus.pdf) · [online](https://www.alphaxiv.org/abs/2611.00544))
  - **Scoperta chiave:** In *progressive disclosure* (il router legge solo `name` + `description`), nuove skill simili spostano il routing da skill preesistenti corrette (*routing interference*).
  - **Soluzione:** `Skill++` riscrive solo `name` e `description` dichiarando: **(1) cosa supporta il body, (2) in cosa differisce dalla skill più vicina nel catalogo, e (3) quali attività correlate esclude**.
  - **Impatto:** A 731 skill, la selezione completa sale dal **36.4% al 76.3%** su 5 router LLM, trasferendosi direttamente all'harness **Codex CLI**.
- **Model Context Protocol (MCP) Tool Descriptions Are Smelly!** — Hasan et al. (2026-10-15, DOI: `10.1145/3858625` / arXiv `2602.14878`, [PDF locale](pdfs/2602.14878-mcp-tool-descriptions-smelly.pdf) · [online](https://doi.org/10.1145/3858625))
  - Su 856 tool di 103 server MCP, il **97.1%** presenta difetti di descrizione. Espandere tutte le 6 componenti descrittive migliora il successo mediano (+5.85 pp) ma **aumenta i passi del +67.46% e causa regressioni nel 16.67% dei casi**; varianti **compatte** mirate preservano l'affidabilità riducendo costo e token.
- **DOCSCHISEL** — Lu et al. (2026-08-10, [PDF locale](pdfs/2608.10037-docschisel.pdf) · [online](https://doi.org/10.48550/arxiv.2608.10037)), **EASYTOOL** — Yuan et al. (2024-01-11, [PDF locale](pdfs/2401.06201-easytool.pdf) · [online](https://huggingface.co/papers/2401.06201)) e **ToolFuzz** — Milev et al. (2025-03-11, [PDF locale](pdfs/2503.04479-toolfuzz.pdf) · [online](https://huggingface.co/papers/2503.04479))
  - `DOCSCHISEL` ottimizza iterativamente i campi descrittivi sulle tracce d'errore (**+95.89%** sulle doc originali, **+75.15%** su `EASYTOOL` e `DRAFT`). `ToolFuzz` individua 20× più input che inducono errori di invocazione per sottospecificazione.

### 2.2 Struttura gerarchica del catalogo, confondibilità e rappresentazione tipizzata
- **When Single-Agent with Skills Replace Multi-Agent Systems and When They Fail** — Li (2026-01-14, [PDF locale](pdfs/2601.04748-single-agent-skills-phase-transition.pdf) · [online](https://huggingface.co/papers/2601.04748))
  - La selezione piatta subisce una **transizione di fase** (crollo improvviso oltre una soglia critica) guidata dalla **confondibilità semantica** più che dalla sola dimensione; il routing **gerarchico** sposta tale limite.
- **Understanding the Hierarchical Structure and Functional Landscape of MCP (MCPacific)** — (2026-10-04, [PDF locale](pdfs/2610.05319-mcpacific-hierarchical-landscape.pdf) · [online](https://www.alphaxiv.org/abs/2610.05319)) & **From REST to MCP (AutoMCP)** — Mastouri et al. (2025-07-21, [PDF locale](pdfs/2507.16044-automcp-rest-to-mcp.pdf) · [online](https://doi.org/10.48550/arxiv.2507.16044))
  - Presentare i candidati tramite una **tassonomia funzionale gerarchica** invece di una lista piatta migliora il completamento fino a **+12 pp Pass@0.75** negli insiemi affollati (`MCPacific`); filtraggio e raggruppamento riducono di 1/3 i tool per API (`AutoMCP`).
- **Cartograph: Federated Tool Discovery with Operator-Attested Retrieval** — (2026-09-13, [PDF locale](pdfs/2609.30293-cartograph.pdf) · [online](https://www.alphaxiv.org/abs/2609.30293))
  - Riduce la scoperta da $O(n)$ (42.450 token) a $O(k)$ (475 token) con card attestate dall'operatore (mescolare stili generativi diversi degrada R@5), diagnosi **Rift** dei cluster confondibili e retrieval a due stadi.
- **Typed Federated Artifacts for the Agentic Web (SYNAPSE1)** — Chakraborty et al. (2026-09-06, [PDF locale](pdfs/2609.06815-synapse1-typed-artifacts.pdf) · [online](https://doi.org/10.48550/arxiv.2609.06815))
  - Mostrare la conoscenza di routing unificata al router sotto forma di **campi strutturati e tipizzati** anziché testo piatto vale **+8.5 punti** su dati puliti e **+7.4 punti** con il 60% di contraddizioni iniettate.

### 2.3 Riduzione della "MCP/Tools Tax", KV-Cache e Hint sul tipo di ritorno
- **CacheRouter: A Dual-Path Tool Routing Architecture with Cache-Preserving Main-Model Isolation** — (2026-08-24, [PDF locale](pdfs/2608.22708-cacherouter.pdf) · [online](https://www.alphaxiv.org/abs/2608.22708))
  - Cambiare ad ogni turno i tool visibili al modello principale invalida la **KV-cache**. Mantenendo fisso il prefisso del modello principale e isolando la scoperta long-tail su un canale dedicato si ottiene il **90.99%–95.2% di cache hit rate** (-88/92% costo input).
- **Tool Attention Is All You Need** — (2026-04-23, [PDF locale](pdfs/2604.21816-tool-attention.pdf) · [online](https://www.alphaxiv.org/abs/2604.21816)) & **SCOUT: Hybrid Semantic Tool Discovery** — (2026-08-25, [PDF locale](pdfs/2608.23992-scout-hybrid-mcp-discovery.pdf) · [online](https://www.alphaxiv.org/abs/2608.23992))
  - `Tool Attention` taglia i token per turno del **95%** (47.3k → 2.4k) con gating sulle precondizioni e lazy schema loading; `SCOUT` riduce i token MCP del **99%** (140.2k → 1.3k) con ricerca ibrida BM25 + dense RRF.
- **Beyond Plain MCP: Do Decision Models and Code Mode Make Tool Use Cheaper and Faster?** — (2026-11-14, [PDF locale](pdfs/2611.19123-beyond-plain-mcp.pdf) · [online](https://www.alphaxiv.org/abs/2611.19123))
  - Dichiarare **return-shape hints** sposta il successo fino a **+39.5 punti** sui modelli meno forti — un impatto superiore all'aggiunta di un router leggero.

---

## 3. Ottimizzazione delle Chiamate e del Routing per Intent e Prompt Semantico

### 3.1 Collasso del routing implicito vs Preselezione esplicita e limite del solo metadato
- **Lost in Implicit Routing: How LLM Agents Fail to Load Relevant Skills at Scale** — Liu et al. (2026-10-13, [PDF locale](pdfs/2610.18522-lost-in-implicit-routing.pdf) · [online](https://huggingface.co/papers/2610.18522))
  - Con 1.000 skill irrilevanti, il routing implicito durante il task crolla: la recall scende dal **73.6% al 27.4%** e il **zero-load rate sale dal 9.3% al 51.6%**. Separare una fase di **preselezione esplicita** ripristina la recall al **73.9%**.
- **SkillRouter: Retrieve-and-Rerank Skill Selection for LLM Agents at Scale** — Zheng et al. (2026-03-23, [PDF locale](pdfs/2603.22455-skillrouter.pdf) · [online](https://huggingface.co/papers/2603.22455))
  - Su ~80K skill di community non curate, rimuovere il body durante il retrieval degrada l'accuratezza di **29–44 pp** (91.7% dell'attenzione cross-encoder sul body): la *progressive disclosure* regge solo se l'intake distilla nel catalogo i segnali operativi del body.

### 3.2 Routing composizionale, compatibilità di insieme e catene Produttore→Consumatore
- **Compositional Skill Routing (SkillWeaver)** — Gao (2026-06-16, [PDF locale](pdfs/2606.18051-skillweaver-compositional-routing.pdf) · [online](https://huggingface.co/papers/2606.18051))
  - L'*Iterative Skill-Aware Decomposition (SAD)* allinea la scomposizione del task al catalogo reale, portando l'accuratezza dal 51.0% al **67.7% (+32.7% relativo)**.
- **Generative Skill Composition (SkillComposer)** — Zhao et al. (2026-06-30, [PDF locale](pdfs/2606.32025-generative-skill-composition.pdf) · [online](https://huggingface.co/papers/2606.32025))
  - Predire **congiuntamente** sottoinsieme, numero e ordine di skill alza il pass rate su SkillsBench di **+23.1 pp** (GPT-5.2-Codex) e **+18.2 pp** (Gemini-3-Pro-Preview).
- **The Menu Is an Execution Prior: State-Path Tool Menus** — (2026-09-08, [PDF locale](pdfs/2609.09395-state-path-tool-menus.pdf) · [online](https://www.alphaxiv.org/abs/2609.09395))
  - Modellare lo *state path* posizionando i **produttori di input prima dei consumatori** alza il successo online su ToolBench da **0.737 a 0.898** (32 tool ordinati battono 128 tool ordinati per rilevanza).
- **Selezione di insieme compatibile e non ridondante:**
  - **Skill Is Not Document (R3-Skill)** — Wang et al. (2026-06-02, [PDF locale](pdfs/2606.03565-r3-skill-compatibility.pdf) · [online](https://doi.org/10.48550/arxiv.2606.03565)): supervisione sulle combinazioni incompatibili rifiutate (**+36.6% relativo** in `Set-Compat`).
  - **Beyond Top-$k$ Skill Retrieval (DSR)** — (2026-09-05, [PDF locale](pdfs/2609.05824-diverse-skill-routing.pdf) · [online](https://www.alphaxiv.org/abs/2609.05824)), **Skill-Composer** — (2026-11-23, [PDF locale](pdfs/2611.30715-skill-composer-marketplace.pdf) · [online](https://www.alphaxiv.org/abs/2611.30715)) e **SkillGraph** — Li et al. (2026-05-12, [PDF locale](pdfs/2605.12039-skillgraph.pdf) · [online](https://huggingface.co/papers/2605.12039)).

### 3.3 Espansione degli intent impliciti, scoperta granulare e adattamento modello×harness
- **Tool-to-Agent Retrieval** — Lumer et al. (2025-11-03, [PDF locale](pdfs/2511.01854-tool-to-agent-retrieval.pdf) · [online](https://doi.org/10.48550/arxiv.2511.01854)): indicizzare insieme capacità granulari ed entry padre migliora **Recall@5 del +19.4%** su LiveMCPBench.
- **Toollery** — (2026-09-02, [PDF locale](pdfs/2609.22218-toollery.pdf) · [online](https://www.alphaxiv.org/abs/2609.22218)) & **ScaleMCP (TDWA)** — Lumer et al. (2025-05-09, [PDF locale](pdfs/2505.06416-scalemcp.pdf) · [online](https://huggingface.co/papers/2505.06416)): espansione lato catalogo con query sintetiche di intent utente.
- **Scaling Enterprise Agent Routing** — (2026-06-16, [PDF locale](pdfs/2606.17519-scaling-enterprise-agent-routing.pdf) · [online](https://www.alphaxiv.org/abs/2606.17519)): isola *retrieval gap* vs *confusion gap* (-10 pp anche con retrieval oracolare) su richieste sottospecificate.
- **SeLMRoute** — Perifanis et al. (2026-09-28, [PDF locale](pdfs/2609.34736-selmroute.pdf) · [online](https://huggingface.co/papers/2609.34736)) & **Intent Detection in the Age of LLMs** — Arora et al. (EMNLP Industry 2024, [PDF locale](pdfs/2024.emnlp-industry.114-intent-detection-llms.pdf) · [online](https://doi.org/10.18653/v1/2024.emnlp-industry.114)): stato semantico esplicito e calibrazione *out-of-scope* (`no_match`).
- **SkillOrchestra** — Wang et al. (2026-02-23, [PDF locale](pdfs/2602.19672-skillorchestra.pdf) · [online](https://arxiv.org/abs/2602.19672)), **Skill Adapter** — (2026-11-12, [PDF locale](pdfs/2611.17007-skill-adapter.pdf) · [online](https://www.alphaxiv.org/abs/2611.17007)), **HM-ROUTER** — (2026-09-26, [PDF locale](pdfs/2609.32213-hm-router.pdf) · [online](https://www.alphaxiv.org/abs/2609.32213)), **EscapeGuard** — (2026-10-03, [PDF locale](pdfs/2610.04409-escapeguard-hallucination-escape.pdf) · [online](https://www.alphaxiv.org/abs/2610.04409)) e **BRIA** — (2026-10-15, [PDF locale](pdfs/2610.22688-bria-execution-guided-tool-use.pdf) · [online](https://www.alphaxiv.org/abs/2610.22688)).

---

## 4. Implicazioni Dirette e Opportunità Concrete per Muro

### Cosa la letteratura 2026 valida già in Muro
1. **Preselezione esplicita (`plan` + sezione `Muro system` in [`muro/system_section.py`](../../muro/system_section.py))** evita il collasso di zero-load del 51.6% documentato in *Lost in Implicit Routing* (`2610.18522`).
2. **Compilazione offline con riconciliazione esplicita dei conflitti ([`prompts/harmonizer.md`](../../prompts/harmonizer.md), ADR-0017/0037)** elimina l'89–98.8% di *silent adjudication* documentato in *Epistemic Parity* (`2610.33128`) e *SkillFusion* (`2610.15481`).
3. **Intent tipizzati con `excludes` + selezione congiunta ordinata + `reads`/`after`/`needs` ([`prompts/classify.md`](../../prompts/classify.md))** rispecchiano i fattori chiave di *Skill++* (`2611.00544`), *SYNAPSE1* (`2609.06815`), *SkillComposer* (`2606.32025`) e *State-Path Menus* (`2609.09395`).

### 5 miglioramenti ad alto impatto derivabili dai paper

| # | Intervento su Muro | File coinvolti | Evidenza dai paper |
| --- | --- | --- | --- |
| **1** | **Differenziazione contrastiva dal vicino più prossimo + diagnosi dei cluster confondibili:** richiedere in armonizzazione/review che ogni intent dichiari in cosa differisce dal vicino semantico più prossimo nel catalogo, mantenendo uniforme lo stile generativo delle card. | [`prompts/harmonizer.md`](../../prompts/harmonizer.md), [`prompts/review.md`](../../prompts/review.md) | *Skill++* (`2611.00544`: +39.9 pp fino a 731 skill), *Cartograph/Rift* (`2609.30293`), *Phase Transition* (`2601.04748`) |
| **2** | **Indice `--brief` arricchito con i flussi produttore→consumatore (`reads`/`outputs`) e intent granulari per le entry:** evitare che `--brief` nasconda i produttori a monte o appiattisca le sotto-capacità dentro la descrizione dell'entry `entries.json`. | [`prompts/classify.md`](../../prompts/classify.md), [`muro/routing.py`](../../muro/routing.py) | *State-Path Menus* (`2609.09395`: 0.737 → 0.898), *Tool-to-Agent Retrieval* (`2511.01854`: +19.4% Recall@5), *SkillWeaver/SAD* (`2606.18051`) |
| **3** | **Audit di fedeltà Body→Metadati + compattezza anti-smell + shape degli output:** verificare in `review` che nessun trigger operativo cruciale del body resti invisibile nei metadati, mantenendo le descrizioni compatte e tipizzando la forma degli `outputs`. | [`prompts/intake.md`](../../prompts/intake.md), [`prompts/review.md`](../../prompts/review.md) | *SkillRouter* (`2603.22455`: -29/44 pp se il segnale resta solo nel body), *MCP Smells* (`10.1145/3858625`: +67.5% step se troppo prolisso), *Beyond Plain MCP* (`2611.19123`: +39.5 pp con return-shape hints) |
| **4** | **Composizione boundary-aware (`condizione → comportamento`) e verifica di conservazione comportamentale nei merge:** quando due skill vengono fuse, preferire gating condizionale esplicito rispetto all'astrazione generica e verificare sugli `eval-cases` che nessuna capacità regredisca. | [`prompts/harmonizer.md`](../../prompts/harmonizer.md) | *HBT* (`2611.36142`), *SkillCommit* (`2608.15165`), *SkillGLoW* (`2609.02217`) |
| **5** | **Stabilità del prefisso KV-cache e rinforzo posizionale delle regole di sistema cross-model:** mantenere immutabile il blocco `Muro system` + session policy tra i turni e tenere conto che in alcune famiglie di modelli le regole solo in testa al system prompt cedono a istruzioni tardive se non richiamate vicino al confine del task/launcher. | [`muro/system_section.py`](../../muro/system_section.py), [`muro/adapters.py`](../../muro/adapters.py) | *CacheRouter* (`2608.22708`: 91–95% cache hit, -88/92% costo), *WhoWins* (`2610.33201`), *Skill Transfer* (`2611.18624`) |
