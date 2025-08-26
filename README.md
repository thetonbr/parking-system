# Sistema de Estacionamento

Sistema backend para gerenciar estacionamento: controlar vagas disponíveis, entrada/saída de veículos e calcular receita com preços dinâmicos.

## Visão Geral

Este sistema integra com o simulador de garagem `cfontes0estapar/garage-sim:1.0.0` para processar eventos de estacionamento em tempo real e fornecer APIs REST para consulta de status e receita.

### Funcionalidades

- [x] **Webhook de Eventos**: Processa eventos ENTRY, PARKED e EXIT do simulador
- [x] **APIs REST**: Consulta status de placas, vagas e receita por setor
- [x] **Preços Dinâmicos**: Ajuste automático baseado na ocupação do setor
- [x] **30 Minutos Grátis**: Primeira meia hora sem cobrança
- [x] **Controle de Lotação**: Rejeita entrada quando setor está 100% ocupado
- [x] **Gestão de Vagas**: Controla ocupação em tempo real

## Como Executar

### Pré-requisitos

- Docker e Docker Compose
- Rust 1.75+ (opcional, para desenvolvimento)

### 1. Executar com Docker Compose (Recomendado)

```bash
# Clonar o repositório
git clone https://github.com/thetonbr/parking-system.git

cd parking-system

# Iniciar simulador e aplicação
docker-compose up -d

# Verificar logs
docker-compose logs -f parking-system
```

### 2. Executar Localmente

```bash
# 1. Iniciar o simulador
docker run -d --network="host" cfontes0estapar/garage-sim:1.0.0

# 2. Executar a aplicação
cargo run

# Ou compilar e executar
cargo build --release
./target/release/parking-system
```

### 3. Verificar se está funcionando

A aplicação estará disponível em: **http://localhost:3003**

```bash
# Testar webhook (simulará evento ENTRY)
curl -X POST http://localhost:3003/webhook \
  -H "Content-Type: application/json" \
  -d '{
    "license_plate": "ABC1234",
    "entry_time": "2025-01-01T12:00:00.000Z",
    "event_type": "ENTRY"
  }'

# Consultar status da placa
curl "http://localhost:3003/plate-status?license_plate=ABC1234"
```

## API Endpoints

### Webhook (Recebe eventos do simulador)

```http
POST /webhook
```

**Eventos suportados:**

- `ENTRY`: Entrada de veículo
- `PARKED`: Veículo estacionado em vaga específica
- `EXIT`: Saída de veículo

### APIs REST

#### 1. Status da Placa

```http
GET /plate-status?license_plate=ABC1234
```

**Resposta:**

```json
{
  "license_plate": "ABC1234",
  "is_parked": true,
  "spot_id": 123,
  "sector": "A",
  "entry_time": "2025-01-01T12:00:00Z",
  "parking_duration_minutes": 45
}
```

#### 2. Status da Vaga

```http
GET /spot-status?spot_id=123
```

**Resposta:**

```json
{
  "spot_id": 123,
  "sector": "A",
  "is_occupied": true,
  "occupant_license_plate": "ABC1234"
}
```

#### 3. Receita por Setor

```http
GET /revenue?sector=A&date_from=2025-01-01&date_to=2025-01-31
```

**Resposta:**

```json
[
  {
    "sector": "A",
    "total_revenue": 150.5,
    "session_count": 12,
    "date_from": "2025-01-01",
    "date_to": "2025-01-31"
  }
]
```

## Regras de Preço

### Preço Dinâmico por Ocupação

- **< 25%**: Desconto de 10%
- **≤ 50%**: Preço normal
- **≤ 75%**: Aumento de 10%
- **≤ 100%**: Aumento de 25%

### Cobrança por Tempo

- **Primeiros 30 minutos**: GRÁTIS
- **Após 30 min**: Cobrança por hora (arredondado para cima)

### Exemplo de Cálculo

```
Setor A: Preço base R$ 10,00
Ocupação: 60% → Preço dinâmico: R$ 11,00
Tempo estacionado: 1h 30min
Cobrança: R$ 11,00 (30min grátis + 1h cobrada)
```

## Fluxo de Eventos

```mermaid
sequenceDiagram
    participant S as Simulador
    participant P as Sistema
    participant DB as Estado

    S->>P: ENTRY event
    P->>DB: Calcula preço dinâmico
    P->>DB: Cria sessão
    P-->>S: Success + entry_price

    S->>P: PARKED event
    P->>DB: Atribui vaga específica
    P->>DB: Marca vaga como ocupada
    P-->>S: Success + spot_id

    S->>P: EXIT event
    P->>DB: Calcula preço final
    P->>DB: Libera vaga
    P->>DB: Registra receita
    P-->>S: Success + final_price
```

## Testes

```bash
# Executar todos os testes
cargo test

# Executar apenas testes de integração
cargo test --test integration_tests

# Executar com saída detalhada
cargo test -- --nocapture
```

### Cobertura de Testes

- [x] Workflow completo (ENTRY → PARKED → EXIT)
- [x] Preços dinâmicos por ocupação
- [x] Regra de 30 minutos grátis
- [x] Status de placas e vagas
- [x] Cálculo de receita
- [x] Validação de eventos inválidos
- [x] Tratamento de erros

## Docker

### Dockerfile

- Multi-stage build otimizado
- Imagem final leve (Debian Bookworm Slim)
- Porta 3003 exposta

### Docker Compose

- **Simulador**: `cfontes0estapar/garage-sim:1.0.0`
- **Aplicação**: Build local
- **Network**: Host mode para comunicação

## Desenvolvimento

### Estrutura do Projeto

```
src/
├── main.rs                 # Ponto de entrada
├── lib.rs                  # Módulos públicos
├── domain/
│   └── entities/
│       └── garage.rs       # Entidades de negócio
└── web/
    ├── dto.rs             # DTOs para API
    ├── handlers.rs        # Handlers HTTP
    └── routes.rs          # Roteamento
tests/
└── integration_tests.rs   # Testes E2E
```

### Comandos Úteis

```bash
# Verificar código
cargo check
cargo clippy
cargo fmt

# Build de produção
cargo build --release

# Executar com logs detalhados
RUST_LOG=debug cargo run
```

## Monitoramento

### Logs Estruturados

- Eventos de entrada, estacionamento e saída
- Cálculos de preço
- Erros e avisos

### Métricas Disponíveis

- Sessões ativas por setor
- Receita acumulada
- Taxa de ocupação
- Tempo médio de permanência

## Configuração

### Variáveis de Ambiente (Opcionais)

```bash
RUST_LOG=info          # Nível de log (debug, info, warn, error)
```

### Portas

- **Aplicação**: 3003 (conforme especificação)
- **Simulador**: 3000 (padrão)

## Suporte

Para dúvidas sobre a integração com o simulador, verifique:

1. Se o simulador está rodando: `docker ps`
2. Se a configuração foi carregada: verificar logs da aplicação
3. Se as coordenadas das vagas estão corretas

## Documentação

- Arquitetura do sistema [Documentação de Arquitetura](docs/arquitetura.md)
- Decisões de Design e Justificativas [Decisões Técnicas](docs/decisoes.md)
- Fluxo de Dados e Eventos (Fluxo de Dados) [API Docs](docs/fluxo.md)

---

**Tecnologias**: Rust 🦀 | Axum | Tokio | Docker | Serde
