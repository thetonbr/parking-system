# Fluxo de Dados e Eventos

## Visão Geral

Este documento detalha como os dados fluem através do sistema, desde a recepção de eventos do simulador até o processamento final e resposta às APIs.

## Fluxo de Inicialização

### **1. Startup da Aplicação**

```mermaid
sequenceDiagram
    participant M as main()
    participant S as Simulador
    participant A as AppState
    participant H as HTTP Server

    M->>M: Inicializar logging
    M->>S: GET /garage (configuração)
    S-->>M: GarageConfig (setores + vagas)
    M->>A: Criar estado compartilhado
    M->>H: Iniciar servidor porta 3003
    H-->>M: Servidor pronto
    M->>M: Log: Sistema iniciado
```

**Detalhamento:**

1. **Logging Setup**: Configuração do sistema de logs estruturados
2. **Busca Configuração**: Requisição HTTP para `http://localhost:8080/garage`
3. **Validação**: Verifica se configuração é válida (setores e vagas)
4. **Estado Inicial**: Cria AppState com configuração e HashMap vazio para sessões
5. **Servidor HTTP**: Inicia Axum server bindado na porta 3003
6. **Ready**: Sistema pronto para receber eventos

**Exemplo de configuração recebida:**

```json
{
  "garage": [{ "sector": "A", "basePrice": 10.0, "max_capacity": 100 }],
  "spots": [
    {
      "id": 1,
      "sector": "A",
      "lat": -23.561684,
      "lng": -46.655981,
      "is_occupied": false
    }
  ]
}
```

## Fluxo Principal: Ciclo de Estacionamento

### **Evento 1: ENTRY (Entrada)**

```mermaid
sequenceDiagram
    participant Sim as Simulador
    participant W as Webhook Handler
    participant D as Domain Logic
    participant S as State (Memory)

    Sim->>W: POST /webhook (ENTRY event)
    W->>W: Validar payload JSON
    W->>D: Extrair dados do evento
    W->>S: Verificar sessão existente
    S-->>W: Não existe sessão
    W->>D: Obter configuração garage
    W->>D: Calcular ocupação atual
    W->>D: Aplicar preço dinâmico
    W->>D: Verificar se setor está lotado
    W->>S: Criar nova sessão
    W-->>Sim: Success + entry_price
```

**Código simplificado:**

```rust
async fn handle_entry_event(
    state: Arc<AppState>,
    payload: serde_json::Value,
) -> Result<Json<serde_json::Value>, StatusCode> {
    // 1. Parse do evento
    let entry_event: EntryEvent = serde_json::from_value(payload)?;

    // 2. Verificar se já existe sessão
    let garage_config = state.garage_config.read().await;
    let mut sessions = state.sessions.write().await;

    if sessions.contains_key(&entry_event.license_plate) {
        return Err(StatusCode::CONFLICT);
    }

    // 3. Calcular preço dinâmico
    let sector = garage_config.garage.first()?.sector.clone();
    if garage_config.is_sector_full(&sector) {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }

    let entry_price = garage_config.get_dynamic_price(&sector);

    // 4. Criar sessão temporária
    let session = ParkingSession {
        license_plate: entry_event.license_plate.clone(),
        spot_id: 0, // Será atribuído no PARKED
        sector,
        entry_time: entry_event.entry_time,
        entry_price,
        // ... outros campos
    };

    sessions.insert(entry_event.license_plate, session);

    Ok(Json(json!({
        "status": "success",
        "message": "Entry processed",
        "entry_price": entry_price
    })))
}
```

**Estados após ENTRY:**

- ✅ Sessão criada em memória
- ✅ Preço de entrada calculado e fixado
- ✅ spot_id = 0 (temporário, será atribuído no PARKED)
- ✅ Vaga física ainda não ocupada

### **Evento 2: PARKED (Estacionamento)**

```mermaid
sequenceDiagram
    participant Sim as Simulador
    participant W as Webhook Handler
    participant D as Domain Logic
    participant S as State (Memory)

    Sim->>W: POST /webhook (PARKED event)
    W->>W: Validar payload JSON
    W->>S: Buscar sessão existente
    S-->>W: Sessão encontrada
    W->>D: Buscar vaga por coordenadas
    D->>D: Calcular distância (lat, lng)
    D-->>W: Vaga mais próxima encontrada
    W->>S: Marcar vaga como ocupada
    W->>S: Atualizar sessão (spot_id, parked_time)
    W-->>Sim: Success + spot_id
```

**Código simplificado:**

```rust
async fn handle_parked_event(
    state: Arc<AppState>,
    payload: serde_json::Value,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let parked_event: ParkedEvent = serde_json::from_value(payload)?;

    // 1. Buscar sessão existente
    let mut garage_config = state.garage_config.write().await;
    let mut sessions = state.sessions.write().await;

    let session = sessions.get_mut(&parked_event.license_plate)
        .ok_or(StatusCode::NOT_FOUND)?;

    // 2. Encontrar vaga por coordenadas
    if let Some(spot) = garage_config.find_spot_by_coordinates(
        parked_event.lat,
        parked_event.lng
    ) {
        // 3. Ocupar vaga e atualizar sessão
        spot.occupy();
        session.spot_id = spot.id;
        session.parked_time = Some(Utc::now());

        Ok(Json(json!({
            "status": "success",
            "message": "Vehicle parked",
            "spot_id": spot.id
        })))
    } else {
        Err(StatusCode::NOT_FOUND)
    }
}
```

**Estados após PARKED:**

- ✅ Vaga física marcada como ocupada
- ✅ spot_id real atribuído à sessão
- ✅ parked_time registrado
- ✅ Coordenadas matched com vaga existente

### **Evento 3: EXIT (Saída)**

```mermaid
sequenceDiagram
    participant Sim as Simulador
    participant W as Webhook Handler
    participant D as Domain Logic
    participant S as State (Memory)

    Sim->>W: POST /webhook (EXIT event)
    W->>W: Validar payload JSON
    W->>S: Buscar sessão existente
    S-->>W: Sessão encontrada
    W->>D: Calcular tempo total
    W->>D: Aplicar regra 30min grátis
    W->>D: Calcular preço final
    W->>S: Atualizar sessão (exit_time, final_price)
    W->>S: Liberar vaga (is_occupied = false)
    W-->>Sim: Success + final_price
```

**Código simplificado:**

```rust
async fn handle_exit_event(
    state: Arc<AppState>,
    payload: serde_json::Value,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let exit_event: ExitEvent = serde_json::from_value(payload)?;

    let mut garage_config = state.garage_config.write().await;
    let mut sessions = state.sessions.write().await;

    if let Some(session) = sessions.get_mut(&exit_event.license_plate) {
        // 1. Calcular preço final (inclui regra 30min grátis)
        let final_price = session.exit(exit_event.exit_time);

        // 2. Liberar vaga
        garage_config.free_spot(session.spot_id);

        Ok(Json(json!({
            "status": "success",
            "message": "Exit processed",
            "final_price": final_price
        })))
    } else {
        Err(StatusCode::NOT_FOUND)
    }
}
```

**Cálculo de Preço Final:**

```rust
pub fn calculate_final_price(&self) -> f64 {
    let duration = self.exit_time?.signed_duration_since(self.entry_time);
    let minutes = duration.num_minutes() as u32;

    if minutes <= 30 {
        return 0.0; // Primeiros 30 minutos grátis
    }

    // Cobrança por hora (arredondado para cima)
    let hours = ((minutes - 30) as f64 / 60.0).ceil() as u32;
    hours as f64 * self.entry_price
}
```

**Estados após EXIT:**

- ✅ final_price calculado e salvo
- ✅ exit_time registrado
- ✅ Vaga liberada (is_occupied = false)
- ✅ Receita contabilizada para consultas futuras

## Fluxo das APIs REST

### **GET /plate-status**

```mermaid
sequenceDiagram
    participant C as Cliente
    participant H as Handler
    participant S as State (Memory)

    C->>H: GET /plate-status?license_plate=ABC123
    H->>H: Validar parâmetros
    H->>S: Buscar sessão por placa
    S-->>H: Sessão encontrada/não encontrada
    H->>H: Calcular tempo estacionado
    H->>H: Montar resposta
    H-->>C: JSON response
```

**Lógica de cálculo:**

```rust
pub async fn get_plate_status(
    State(state): State<Arc<AppState>>,
    Query(params): Query<PlateStatusQuery>,
) -> Result<Json<PlateStatusResponse>, StatusCode> {
    let sessions = state.sessions.read().await;

    if let Some(session) = sessions.get(&params.license_plate) {
        let is_parked = session.exit_time.is_none();
        let parking_duration = if is_parked {
            Some(Utc::now().signed_duration_since(session.entry_time).num_minutes())
        } else {
            None
        };

        Ok(Json(PlateStatusResponse {
            license_plate: params.license_plate,
            is_parked,
            spot_id: Some(session.spot_id),
            sector: Some(session.sector.clone()),
            entry_time: Some(session.entry_time),
            parking_duration_minutes: parking_duration,
        }))
    } else {
        // Placa não encontrada
        Ok(Json(PlateStatusResponse {
            license_plate: params.license_plate,
            is_parked: false,
            spot_id: None,
            sector: None,
            entry_time: None,
            parking_duration_minutes: None,
        }))
    }
}
```

### **GET /spot-status**

```mermaid
sequenceDiagram
    participant C as Cliente
    participant H as Handler
    participant S as State (Memory)

    C->>H: GET /spot-status?spot_id=123
    H->>H: Validar parâmetros
    H->>S: Buscar vaga na configuração
    S-->>H: Vaga encontrada/não encontrada
    H->>S: Buscar ocupante se vaga ocupada
    S-->>H: Placa do ocupante ou null
    H->>H: Montar resposta
    H-->>C: JSON response
```

### **GET /revenue**

```mermaid
sequenceDiagram
    participant C as Cliente
    participant H as Handler
    participant S as State (Memory)

    C->>H: GET /revenue?sector=A&date_from=...
    H->>H: Validar parâmetros e aplicar defaults
    H->>S: Iterar todas as sessões
    S-->>H: Lista de sessões
    H->>H: Filtrar por setor (se especificado)
    H->>H: Filtrar por data (range)
    H->>H: Somar receitas por setor
    H->>H: Contar sessões por setor
    H-->>C: Array de receitas por setor
```

**Lógica de agregação:**

```rust
// Para cada sessão completada (com final_price)
for session in sessions.values() {
    if let Some(final_price) = session.final_price {
        let entry = revenue_by_sector
            .entry(session.sector.clone())
            .or_insert((0.0, 0));
        entry.0 += final_price;  // Soma receita
        entry.1 += 1;            // Conta sessão
    }
}
```

## Fluxo de Preços Dinâmicos

### **Cálculo de Ocupação**

```mermaid
flowchart TD
    A[Evento ENTRY] --> B{Calcular ocupação do setor}
    B --> C[Contar vagas ocupadas]
    C --> D[Contar total de vagas]
    D --> E[Calcular percentual]
    E --> F{Percentual < 25%?}
    F -->|Sim| G[Desconto 10%]
    F -->|Não| H{Percentual <= 50%?}
    H -->|Sim| I[Preço normal]
    H -->|Não| J{Percentual <= 75%?}
    J -->|Sim| K[Aumento 10%]
    J -->|Não| L[Aumento 25%]
    G --> M[Aplicar preço na sessão]
    I --> M
    K --> M
    L --> M
```

**Implementação:**

```rust
pub fn get_dynamic_price(&self, sector: &str) -> f64 {
    let base_price = self.get_base_price(sector);
    let occupancy = self.sector_occupancy_percentage(sector);

    match occupancy {
        x if x < 25.0 => base_price * 0.9,   // 10% desconto
        x if x <= 50.0 => base_price,        // Preço normal
        x if x <= 75.0 => base_price * 1.1,  // 10% aumento
        _ => base_price * 1.25,              // 25% aumento
    }
}

pub fn sector_occupancy_percentage(&self, sector: &str) -> f64 {
    let spots_in_sector: Vec<_> = self.spots
        .iter()
        .filter(|s| s.sector == sector)
        .collect();

    if spots_in_sector.is_empty() {
        return 0.0;
    }

    let occupied = spots_in_sector.iter().filter(|s| s.is_occupied).count();
    (occupied as f64 / spots_in_sector.len() as f64) * 100.0
}
```

## Fluxo de Cálculo Final

### **Regra dos 30 Minutos Grátis**

```mermaid
flowchart TD
    A[Evento EXIT] --> B[Calcular tempo total]
    B --> C{Tempo <= 30 min?}
    C -->|Sim| D[Preço = R$ 0,00]
    C -->|Não| E[Subtrair 30 min grátis]
    E --> F[Converter para horas]
    F --> G[Arredondar para cima]
    G --> H[Multiplicar pelo preço de entrada]
    H --> I[Preço final calculado]
    D --> I
```

**Exemplo prático:**

```
Entrada: 12:00 - Preço dinâmico: R$ 11,00 (setor 60% ocupado)
Saída: 13:45 - Tempo total: 1h 45min (105 minutos)

Cálculo:
- Primeiros 30min: GRÁTIS
- Tempo cobrado: 105 - 30 = 75 minutos
- Horas: 75 ÷ 60 = 1,25 → arredondar para cima = 2 horas
- Preço final: 2 × R$ 11,00 = R$ 22,00
```

## Gerenciamento de Estado

### **Concorrência e Locks**

```mermaid
sequenceDiagram
    participant T1 as Thread 1 (ENTRY)
    participant T2 as Thread 2 (API)
    participant GC as garage_config
    participant SS as sessions

    par Leitura Concorrente
        T1->>GC: read().await
        T2->>GC: read().await
    end

    par Escrita Exclusiva
        T1->>SS: write().await
        Note over SS: T2 aguarda lock
        T1->>SS: insert(session)
        T1->>SS: libera write lock
        T2->>SS: read().await
    end
```

**Estratégia de Locks:**

1. **garage_config**: Majoritariamente `read()`, `write()` só no PARKED/EXIT
2. **sessions**: `write()` para modificações, `read()` para consultas
3. **Granularidade**: Locks separados para evitar contenção
4. **Duração**: Locks mantidos pelo mínimo tempo possível

## Tratamento de Erros

### **Fluxo de Validação**

```mermaid
flowchart TD
    A[Requisição HTTP] --> B{JSON válido?}
    B -->|Não| C[400 Bad Request]
    B -->|Sim| D{Campos obrigatórios?}
    D -->|Não| C
    D -->|Sim| E{Placa já existe?}
    E -->|ENTRY: Sim| F[409 Conflict]
    E -->|EXIT: Não| G[404 Not Found]
    E -->|OK| H{Setor lotado?}
    H -->|Sim| I[503 Service Unavailable]
    H -->|Não| J[Processar evento]
    J --> K[200 Success]
```

**Códigos de Status:**

- `200`: Sucesso
- `400`: JSON inválido ou campos faltando
- `404`: Sessão/vaga não encontrada
- `409`: Tentativa de criar sessão duplicada
- `503`: Setor com 100% de ocupação

## Métricas e Observabilidade

### **Logs Estruturados**

```rust
info!("Processing ENTRY event for vehicle: {}", license_plate);
warn!("Sector {} is full, rejecting entry", sector);
error!("No available spot found at coordinates ({}, {})", lat, lng);
```

**Eventos logados:**

- ✅ Entrada de veículos com preço calculado
- ✅ Estacionamento em vaga específica
- ✅ Saída com preço final
- ⚠️ Tentativas de entrada em setor lotado
- ❌ Erros de validação e processamento

## Resumo do Fluxo

Este fluxo de dados foi projetado para ser:

- ✅ **Simples**: Eventos processados sequencialmente
- ✅ **Rápido**: Estado em memória, locks granulares
- ✅ **Confiável**: Validações em cada etapa
- ✅ **Observável**: Logs detalhados de cada operação
- ✅ **Consistente**: Estado sempre válido após cada operação

O design assegura que cada evento seja processado atomicamente, mantendo a consistência do estado e fornecendo feedback imediato ao simulador e APIs.
