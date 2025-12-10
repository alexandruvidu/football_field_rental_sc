# Environment and Variables
PROXY=https://devnet-api.multiversx.com
PROJECT="output/football-field-manager.wasm"

# Wallets
# Ensure these files exist in your directory or update the path
USER1="1.pem"
USER2="2.pem"
USER3="3.pem"
USER4="4.pem"
MANAGER="1.pem"

# Load state
ADDRESS=$(mxpy data load --key=address-devnet)
DEPLOY_TRANSACTION=$(mxpy data load --key=deployTransaction-devnet)

deploy() {
    WALLET=${1:-$MANAGER}
    if [ -z "$WALLET" ]; then echo "Usage: deploy <wallet_pem>"; return 1; fi
    
    mxpy --verbose contract deploy --bytecode=${PROJECT} --pem=${WALLET} --gas-limit=60000000 --send --outfile="deploy-devnet.interaction.json" --proxy=${PROXY} || return

    TRANSACTION=$(mxpy data parse --file="deploy-devnet.interaction.json" --expression="data['emittedTransactionHash']")
    ADDRESS=$(mxpy data parse --file="deploy-devnet.interaction.json" --expression="data['contractAddress']")

    mxpy data store --key=address-devnet --value=${ADDRESS}
    mxpy data store --key=deployTransaction-devnet --value=${TRANSACTION}

    echo ""
    echo "Smart contract address: ${ADDRESS}"
}


createFootballSlot() {
    WALLET=$1
    START=$2
    END=$3
    PAYMENT=$4
    
    if [ -z "$WALLET" ] || [ -z "$START" ] || [ -z "$END" ] || [ -z "$PAYMENT" ]; then
        echo "Usage: createFootballSlot <wallet_pem> <start> <end> <payment_egld>"
        return 1
    fi

    PAYMENT_WEI=$(echo "$PAYMENT * 1000000000000000000" | bc | cut -d'.' -f1)
    
    mxpy --verbose contract call ${ADDRESS} --pem=${WALLET} --function="create_football_slot" --arguments ${START} ${END} --value=${PAYMENT_WEI} --gas-limit=10000000 --proxy=${PROXY} --send
}

participateToFootballSlot() {
    WALLET=$1
    SLOT_ID=$2
    PAYMENT=$3

    if [ -z "$WALLET" ] || [ -z "$SLOT_ID" ] || [ -z "$PAYMENT" ]; then
        echo "Usage: participateToFootballSlot <wallet_pem> <slot_id> <payment_egld>"
        return 1
    fi

    PAYMENT_WEI=$(echo "$PAYMENT * 1000000000000000000" | bc | cut -d'.' -f1)

    mxpy --verbose contract call ${ADDRESS} --pem=${WALLET} --function="participate_to_football_slot" --arguments ${SLOT_ID} --value=${PAYMENT_WEI} --gas-limit=10000000 --proxy=${PROXY} --send
}

cancelFootballSlot() {
    WALLET=$1
    SLOT_ID=$2

    if [ -z "$WALLET" ] || [ -z "$SLOT_ID" ]; then
        echo "Usage: cancelFootballSlot <wallet_pem> <slot_id>"
        return 1
    fi

    mxpy --verbose contract call ${ADDRESS} --pem=${WALLET} --function="cancel_football_slot" --arguments ${SLOT_ID} --gas-limit=10000000 --proxy=${PROXY} --send
}

setFootballFieldManager() {
    WALLET=$1
    MANAGER_ADDRESS=$2

    if [ -z "$WALLET" ] || [ -z "$MANAGER_ADDRESS" ]; then
        echo "Usage: setFootballFieldManager <wallet_pem> <new_manager_address>"
        return 1
    fi

    mxpy --verbose contract call ${ADDRESS} --pem=${WALLET} --function="set_football_field_manager" --arguments ${MANAGER_ADDRESS} --gas-limit=5000000 --proxy=${PROXY} --send

    mxpy data store --key=manager-address-devnet --value=${MANAGER_ADDRESS}
}

payRemainingCost() {
    WALLET=$1
    SLOT_ID=$2
    PAYMENT=$3

    if [ -z "$WALLET" ] || [ -z "$SLOT_ID" ] || [ -z "$PAYMENT" ]; then
        echo "Usage: payRemainingCost <wallet_pem> <slot_id> <payment_egld>"
        return 1
    fi

    PAYMENT_WEI=$(echo "$PAYMENT * 1000000000000000000" | bc | cut -d'.' -f1)

    mxpy --verbose contract call ${ADDRESS} --pem=${WALLET} --function="pay_remaining_cost" --arguments ${SLOT_ID} --value=${PAYMENT_WEI} --gas-limit=10000000 --proxy=${PROXY} --send
}

payCourt() {
    WALLET=$1
    SLOT_ID=$2

    if [ -z "$WALLET" ] || [ -z "$SLOT_ID" ]; then
        echo "Usage: payCourt <wallet_pem> <slot_id>"
        return 1
    fi

    mxpy --verbose contract call ${ADDRESS} --pem=${WALLET} --function="pay_court" --arguments ${SLOT_ID} --gas-limit=10000000 --proxy=${PROXY} --send
}

setFootballCourtCost() {
    WALLET=$1
    COST=$2

    if [ -z "$WALLET" ] || [ -z "$COST" ]; then
        echo "Usage: setFootballCourtCost <wallet_pem> <cost_egld>"
        return 1
    fi

    COST_WEI=$(echo "$COST * 1000000000000000000" | bc | cut -d'.' -f1)
    mxpy --verbose contract call ${ADDRESS} --pem=${WALLET} --function="set_football_court_cost" --arguments ${COST_WEI} --gas-limit=5000000 --proxy=${PROXY} --send
}

confirmSlot() {
    WALLET=$1
    SLOT_ID=$2

    if [ -z "$WALLET" ] || [ -z "$SLOT_ID" ]; then
        echo "Usage: confirmSlot <wallet_pem> <slot_id>"
        return 1
    fi

    mxpy --verbose contract call ${ADDRESS} --pem=${WALLET} --function="confirm_slot" --arguments ${SLOT_ID} --gas-limit=5000000 --proxy=${PROXY} --send
}

# Views

getSlotStatus() {
    SLOT_ID=$1
    if [ -z "$SLOT_ID" ]; then echo "Usage: getSlotStatus <slot_id>"; return 1; fi
    mxpy --verbose contract query ${ADDRESS} --function="get_slot_status" --arguments ${SLOT_ID} --proxy=${PROXY} --abi="output/football-field-manager.abi.json"
}

getFootballFieldManagerAddress() {
    mxpy --verbose contract query ${ADDRESS} --function="football_field_manager_address" --proxy=${PROXY} --abi="output/football-field-manager.abi.json"
}

getFootballCourtCost() {
    mxpy --verbose contract query ${ADDRESS} --function="football_court_cost" --proxy=${PROXY} --abi="output/football-field-manager.abi.json"
}

getParticipants() {
    SLOT_ID=$1
    if [ -z "$SLOT_ID" ]; then echo "Usage: getParticipants <slot_id>"; return 1; fi
    mxpy --verbose contract query ${ADDRESS} --function="participants" --arguments ${SLOT_ID} --proxy=${PROXY} --abi="output/football-field-manager.abi.json"
}

getParticipantContribution() {
    SLOT_ID=$1
    PARTICIPANT=$2
    if [ -z "$SLOT_ID" ] || [ -z "$PARTICIPANT" ]; then echo "Usage: getParticipantContribution <slot_id> <participant_address>"; return 1; fi
    mxpy --verbose contract query ${ADDRESS} --function="participant_contribution" --arguments ${SLOT_ID} ${PARTICIPANT} --proxy=${PROXY} --abi="output/football-field-manager.abi.json"
}

getReservedSlot() {
    SLOT_ID=$1
    if [ -z "$SLOT_ID" ]; then echo "Usage: getReservedSlot <slot_id>"; return 1; fi
    mxpy --verbose contract query ${ADDRESS} --function="reserved_slot" --arguments ${SLOT_ID} --proxy=${PROXY} --abi="output/football-field-manager.abi.json"
}

getNextSlotId() {
    mxpy --verbose contract query ${ADDRESS} --function="next_slot_id" --proxy=${PROXY} --abi="output/football-field-manager.abi.json"
}

getParticipationDeposit() {
    mxpy --verbose contract query ${ADDRESS} --function="participation_deposit" --proxy=${PROXY} --abi="output/football-field-manager.abi.json"
}
