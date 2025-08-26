# Arquitetura do Sistema

## Visão Geral

O Sistema de Estacionamento foi projetado com uma **arquitetura simples e eficiente** que prioriza clareza, manutenibilidade e performance para atender aos requisitos específicos do projeto.

## Princípios Arquiteturais

### 1. **Simplicidade Primeiro**

- **Por quê**: O sistema tem requisitos bem definidos e escopo limitado
- **Como**: Evita over-engineering, mantém apenas o essencial
- **Benefício**: Código mais fácil de entender, manter e debugar

### 2. **Separação de Responsabilidades**

- **Por quê**: Facilita manutenção e testes
- **Como**: Camadas bem definidas (domain, web)
- **Benefício**: Mudanças isoladas não afetam todo o sistema

### 3. **Performance e Concorrência**

- **Por quê**: Sistema precisa processar eventos em tempo real
- **Como**: Async/await, locks granulares, estado em memória
- **Benefício**: Resposta rápida e processamento concorrente

## 🏛️ Estrutura de Camadas

```
┌─────────────────────────────────────┐
│              WEB LAYER              │
│  ┌─────────┐ ┌─────────┐ ┌────────┐ │
│  │   DTO   │ │Handlers │ │ Routes │ │
│  └─────────┘ └─────────┘ └────────┘ │
└─────────────────┬───────────────────┘
                  │
┌─────────────────▼───────────────────┐
│            DOMAIN LAYER             │
│  ┌─────────────────────────────────┐ │
│  │           Entities              │ │
│  │  • GarageConfig                 │ │
│  │  • ParkingSession               │ │
│  │  • ParkingSpot                  │ │
│  └─────────────────────────────────┘ │
└─────────────────────────────────────┘
```

## Estrutura de Diretórios

```
src/
├── main.rs              # Ponto de entrada da aplicação
├── lib.rs               # Definições públicas dos módulos
│
├── domain/              # Camada de Domínio (Business Logic)
│   └── entities/
│       └── garage.rs    # Entidades principais do negócio
│
└── web/                 # Camada Web (HTTP/API)
    ├── dto.rs          # Data Transfer Objects
    ├── handlers.rs     # Manipuladores HTTP
    └── routes.rs       #  Definição de rotas
```

## Camada de Domínio

### **Responsabilidades**

- Regras de negócio do estacionamento
- Cálculos de preço dinâmico
- Gestão do estado das vagas e sessões
- Validações de ocupação

### **Entidades Principais**

#### `GarageConfig`

```rust
pub struct GarageConfig {
    pub garage: Vec<GarageSector>,  // Configuração dos setores
    pub spots: Vec<ParkingSpot>,    // Vagas disponíveis
}
```

**Responsabilidades:**

- Calcular ocupação por setor
- Determinar preços dinâmicos
- Encontrar vagas por coordenadas
- Controlar capacidade máxima

#### `ParkingSession`

```rust
pub struct ParkingSession {
    pub license_plate: String,
    pub spot_id: u32,
    pub sector: String,
    pub entry_time: DateTime<Utc>,
    pub parked_time: Option<DateTime<Utc>>,
    pub exit_time: Option<DateTime<Utc>>,
    pub final_price: Option<f64>,
    pub entry_price: f64,
}
```

**Responsabilidades:**

- Gerenciar ciclo de vida da sessão
- Calcular preço final considerando tempo
- Aplicar regra dos 30 minutos grátis

#### `ParkingSpot`

```rust
pub struct ParkingSpot {
    pub id: u32,
    pub sector: String,
    pub lat: f64,
    pub lng: f64,
    pub is_occupied: bool,
}
```

**Responsabilidades:**

- Controlar estado de ocupação
- Localização geográfica para matching

### **Por que essa estrutura?**

[x] **Simplicidade**: Apenas 3 entidades principais cobrem todo o domínio
[x] **Clareza**: Cada entidade tem responsabilidade bem definida  
[x] **Extensibilidade**: Fácil adicionar novas regras sem quebrar o existente
[x] **Testabilidade**: Lógica de negócio isolada e testável

## Camada Web

### **Responsabilidades**

- Receber requisições HTTP
- Serializar/deserializar dados JSON
- Validar entrada de dados
- Orquestrar chamadas para o domínio
- Retornar respostas padronizadas

### **Componentes**

#### `dto.rs` - Data Transfer Objects

```rust
// Estruturas para entrada e saída da API
pub struct PlateStatusQuery { ... }
pub struct PlateStatusResponse { ... }
pub struct EntryEvent { ... }
```

**Por que DTOs separados?**

- [x] **Controle de Interface**: API independente das entidades internas
- [x] **Validação**: Regras específicas para cada endpoint
- [x] **Versionamento**: Mudanças internas não afetam API

#### `handlers.rs` - Manipuladores HTTP

```rust
// Funções async que processam requisições
pub async fn get_plate_status(...) -> Result<Json<...>, StatusCode>
pub async fn webhook_handler(...) -> Result<Json<...>, StatusCode>
```

**Por que separar handlers?**

- [x] **Reutilização**: Lógica compartilhada entre rotas
- [x] **Testabilidade**: Cada handler pode ser testado isoladamente
- [x] **Organização**: Código agrupado por responsabilidade

#### `routes.rs` - Definição de Rotas

```rust
pub fn create_app_router(app_state: Arc<AppState>) -> Router {
    Router::new()
        .route("/plate-status", get(get_plate_status))
        .route("/webhook", post(webhook_handler))
        // ...
}
```

**Por que centralizar rotas?**

- [x] **Visão Geral**: Todas as rotas em um lugar
- [x] **Configuração**: Middlewares e estado aplicados consistentemente
- [x] **Documentação**: Fácil entender a API completa

## Gestão de Estado

### **AppState - Estado Compartilhado**

```rust
pub struct AppState {
    pub garage_config: Arc<RwLock<GarageConfig>>,
    pub sessions: Arc<RwLock<HashMap<String, ParkingSession>>>,
}
```

### **Por que essa abordagem?**

#### **Arc (Atomic Reference Counter)**

- [x] **Compartilhamento**: Múltiples threads acessam o mesmo estado
- [x] **Performance**: Zero-copy entre threads
- [x] **Segurança**: Gerenciamento automático de memória

#### **RwLock (Reader-Writer Lock)**

- [x] **Concorrência**: Múltiplas leituras simultâneas
- [x] **Consistência**: Escrita exclusiva previne race conditions
- [x] **Performance**: Leituras não bloqueiam outras leituras

#### **Estado em Memória vs Banco de Dados**

**Decisão**: Estado em memória (HashMap)

**Justificativas:**

- [x] **Simplicidade**: Sem configuração de BD
- [x] **Performance**: Acesso instantâneo aos dados
- [x] **Desenvolvimento**: Menos dependências externas
- [x] **Escopo**: Sistema single-instance conforme especificação

**Trade-offs aceitos:**

- ❌ **Persistência**: Dados perdidos ao reiniciar (aceitável para simulação)
- ❌ **Escalabilidade**: Limitado a uma instância (suficiente para o caso)

## Entrada da Aplicação (main.rs)

### **Responsabilidades**

1. **Configuração de Logging**: Inicializa sistema de logs estruturados
2. **Integração com Simulador**: Busca configuração da garagem
3. **Inicialização do Estado**: Cria AppState compartilhado
4. **Servidor HTTP**: Configura e inicia servidor Axum

### **Fluxo de Inicialização**

```rust
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Setup logging
    tracing_subscriber::fmt::init();

    // 2. Fetch garage config from simulator
    let garage_config = fetch_garage_config().await?;

    // 3. Create shared state
    let app_state = Arc::new(AppState::new(garage_config));

    // 4. Create router with state
    let app = create_app_router(app_state);

    // 5. Start server on port 3003
    let listener = TcpListener::bind("0.0.0.0:3003").await?;
    axum::serve(listener, app).await?;

    Ok(())
}
```

**Por que essa sequência?**

- [x] **Fail Fast**: Falha rápida se simulador não estiver disponível
- [x] **Estado Válido**: Aplicação só inicia com configuração válida
- [x] **Logs Estruturados**: Observabilidade desde o início

## Testabilidade

### **Arquitetura Testável**

#### **Separação de Responsabilidades**

- [x] **Domínio**: Testável sem HTTP
- [x] **Handlers**: Testáveis com TestServer
- [x] **Integração**: Testes E2E completos

#### **Injeção de Dependências**

```rust
// Estado injetado nos handlers
pub async fn get_plate_status(
    State(state): State<Arc<AppState>>,  // ← Injetado
    Query(params): Query<PlateStatusQuery>,
) -> Result<Json<PlateStatusResponse>, StatusCode>
```

#### **Mocks e Fixtures**

```rust
// Fácil criação de estados de teste
fn create_test_garage_config() -> GarageConfig { ... }
async fn create_test_server() -> TestServer { ... }
```

## Decisões Técnicas Justificadas

### **Rust + Axum**

**Por quê escolhidos:**

- [x] **Performance**: Sistema de tipos zero-cost, concorrência segura
- [x] **Confiabilidade**: Memory safety, thread safety
- [x] **Axum**: Framework moderno, type-safe, excelente para APIs

### **Arquitetura Assíncrona**

**Por quê async/await:**

- [x] **Concorrência**: Múltiplas requisições simultâneas
- [x] **Efficiency**: Menos threads, mais throughput
- [x] **Integração**: HTTP client assíncrono para simulador

### **JSON APIs**

**Por quê JSON:**

- [x] **Simplicidade**: Fácil debug e integração
- [x] **Padrão**: Esperado pelo simulador
- [x] **Ferramentas**: Excelente suporte de bibliotecas

## Benefícios da Arquitetura

### **Para Desenvolvimento**

- **Rápido setup**: Poucos comandos para executar
- **Fácil debug**: Logs claros, código simples
- **Testável**: Testes rápidos e confiáveis

### **Para Operação**

- **Performance**: Baixa latência, alta concorrência
- **Observabilidade**: Logs estruturados, métricas claras
- **Deploy**: Container leve, startup rápido

### **Para Manutenção**

- **Legibilidade**: Código auto-documentado
- **Modificabilidade**: Mudanças localizadas
- **Segurança**: Type safety, memory safety

## Conclusão

Esta arquitetura **simples mas robusta** atende perfeitamente aos requisitos do projeto:

- [x] **Funcionalidade completa**: Todas as especificações implementadas
- [x] **Código limpo**: Fácil de entender e manter
- [x] **Performance adequada**: Resposta rápida para eventos
- [x] **Extensível**: Fácil adicionar novas funcionalidades
- [x] **Testável**: Cobertura completa de testes

A escolha por **simplicidade** ao invés de **complexidade desnecessária** resulta em um sistema mais confiável, manutenível e adequado ao escopo do projeto.
