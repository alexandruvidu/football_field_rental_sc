use multiversx_sc::types::{Address};
use multiversx_sc_scenario::imports::*;
use football_field_manager::*;

const WASM_PATH: &'static str = "output/football-field-manager.wasm";

struct ContractSetup<ContractObjBuilder>
where
    ContractObjBuilder: 'static + Copy + Fn() -> football_field_manager::ContractObj<DebugApi>,
{
    pub blockchain_wrapper: BlockchainStateWrapper,
    pub owner_address: Address,
    pub first_user_address: Address,
    pub second_user_address: Address,
    pub third_user_address: Address,
    pub fourth_user_address: Address,
    pub contract_wrapper: ContractObjWrapper<football_field_manager::ContractObj<DebugApi>, ContractObjBuilder>,
}

impl<ContractObjBuilder> ContractSetup<ContractObjBuilder>
where
    ContractObjBuilder: 'static + Copy + Fn() -> football_field_manager::ContractObj<DebugApi>,
{
    pub fn new(builder: ContractObjBuilder) -> Self {
        let mut blockchain_wrapper = BlockchainStateWrapper::new();
        let owner_address = blockchain_wrapper.create_user_account(&rust_biguint!(10_000_000_000_000_000_000));
        let first_user_address = blockchain_wrapper.create_user_account(&rust_biguint!(10_000_000_000_000_000_000));
        let second_user_address = blockchain_wrapper.create_user_account(&rust_biguint!(10_000_000_000_000_000_000));
        let third_user_address = blockchain_wrapper.create_user_account(&rust_biguint!(10_000_000_000_000_000_000));
        let fourth_user_address = blockchain_wrapper.create_user_account(&rust_biguint!(10_000_000_000_000_000_000));

        let contract_wrapper = blockchain_wrapper.create_sc_account(
            &rust_biguint!(0),
            Some(&owner_address),
            builder,
            WASM_PATH,
        );

        blockchain_wrapper
            .execute_tx(&owner_address, &contract_wrapper, &rust_biguint!(0), |sc| {
                sc.init();
            })
            .assert_ok();

        ContractSetup {
            blockchain_wrapper,
            owner_address,
            first_user_address,
            second_user_address,
            third_user_address,
            fourth_user_address,
            contract_wrapper,
        }
    }
}

#[test]
fn test_init() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);
    setup.blockchain_wrapper
        .execute_query(&setup.contract_wrapper, |sc| {
            let cost = sc.football_court_cost().get();
            assert_eq!(cost, managed_biguint!(1_000_000_000_000_000_000)); // 1 EGLD

            let deposit = sc.participation_deposit();
            assert_eq!(deposit, managed_biguint!(10_000_000_000_000_000)); // 0.01 EGLD
        })
        .assert_ok();
}

#[test]
fn test_create_football_slot() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_query(&setup.contract_wrapper, |sc| {
            let slot = sc.reserved_slot(1).get();
            assert_eq!(slot.start, 100);
            assert_eq!(slot.end, 200);
            assert_eq!(slot.payer, managed_address!(&setup.first_user_address));
            assert_eq!(slot.amount, managed_biguint!(10_000_000_000_000_000));
            assert!(!slot.is_confirmed);
        })
        .assert_ok();
}

#[test]
fn test_create_slot_invalid_time() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(200, 100);
        })
        .assert_user_error("Start time must be before end time");
}

#[test]
fn test_create_slot_overlap() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    // Slot 1: 100 - 200
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    // Slot 2: 150 - 250 (Overlaps)
    setup.blockchain_wrapper
        .execute_tx(&setup.second_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(150, 250);
        })
        .assert_user_error("The new slot overlaps with an existing slot");
}

#[test]
fn test_create_slot_wrong_deposit() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    // Try to create with 0.02 EGLD instead of 0.01
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(20_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_user_error("Sent amount does not match the participation deposit");
}

#[test]
fn test_participate_to_football_slot() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    // Create slot first
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    // Participate
    setup.blockchain_wrapper
        .execute_tx(&setup.second_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.participate_to_football_slot(1);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_query(&setup.contract_wrapper, |sc| {
            let slot = sc.reserved_slot(1).get();
            assert_eq!(slot.amount, managed_biguint!(20_000_000_000_000_000)); // 2 deposits

            let participants = sc.participants(1);
            assert!(participants.contains(&managed_address!(&setup.second_user_address)));
        })
        .assert_ok();
}

#[test]
fn test_participate_already_joined() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    // The creator is automatically added as a participant, so joining again should fail
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.participate_to_football_slot(1);
        })
        .assert_user_error("You have already joined this slot");
}

#[test]
fn test_participate_wrong_amount() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    // Try to join with 0 amount
    setup.blockchain_wrapper
        .execute_tx(&setup.second_user_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.participate_to_football_slot(1);
        })
        .assert_user_error("Incorrect participation deposit amount");
}

#[test]
fn test_participate_slot_not_exist() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.participate_to_football_slot(999);
        })
        .assert_user_error("This slot does not exist");
}

#[test]
fn test_max_participants_overflow() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    // Create slot (1 participant)
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    // Add 99 more participants (total 100)
    for _ in 0..99 {
        let user = setup.blockchain_wrapper.create_user_account(&rust_biguint!(10_000_000_000_000_000_000));
        setup.blockchain_wrapper
            .execute_tx(&user, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
                sc.participate_to_football_slot(1);
            })
            .assert_ok();
    }

    // Try to add 101st participant
    let user = setup.blockchain_wrapper.create_user_account(&rust_biguint!(10_000_000_000_000_000_000));
    setup.blockchain_wrapper
        .execute_tx(&user, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.participate_to_football_slot(1);
        })
        .assert_user_error("Slot is full");
}

#[test]
fn test_multiple_participants_flow() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    // 1. Create slot (User 1)
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    // 2. Join (User 2)
    setup.blockchain_wrapper
        .execute_tx(&setup.second_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.participate_to_football_slot(1);
        })
        .assert_ok();

    // 3. Join (User 3)
    setup.blockchain_wrapper
        .execute_tx(&setup.third_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.participate_to_football_slot(1);
        })
        .assert_ok();

    // 4. Join (User 4)
    setup.blockchain_wrapper
        .execute_tx(&setup.fourth_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.participate_to_football_slot(1);
        })
        .assert_ok();

    // Check participants
    setup.blockchain_wrapper
        .execute_query(&setup.contract_wrapper, |sc| {
            let participants = sc.participants(1);
            assert_eq!(participants.len(), 4);
            assert!(participants.contains(&managed_address!(&setup.first_user_address)));
            assert!(participants.contains(&managed_address!(&setup.second_user_address)));
            assert!(participants.contains(&managed_address!(&setup.third_user_address)));
            assert!(participants.contains(&managed_address!(&setup.fourth_user_address)));

            let slot = sc.reserved_slot(1).get();
            // 4 * 0.01 = 0.04 EGLD
            assert_eq!(slot.amount, managed_biguint!(40_000_000_000_000_000));
        })
        .assert_ok();

    // 5. Pay remaining cost
    // Total: 1 EGLD. Paid: 0.04 EGLD. Remaining: 0.96 EGLD.
    // Per person: 0.96 / 4 = 0.24 EGLD = 240_000_000_000_000_000
    let remaining_per_person = rust_biguint!(240_000_000_000_000_000);

    let users = vec![
        setup.first_user_address.clone(),
        setup.second_user_address.clone(),
        setup.third_user_address.clone(),
        setup.fourth_user_address.clone(),
    ];

    for user in users {
        setup.blockchain_wrapper
            .execute_tx(&user, &setup.contract_wrapper, &remaining_per_person, |sc| {
                sc.pay_remaining_cost(1);
            })
            .assert_ok();
    }

    // Check total amount
    setup.blockchain_wrapper
        .execute_query(&setup.contract_wrapper, |sc| {
            let slot = sc.reserved_slot(1).get();
            assert_eq!(slot.amount, managed_biguint!(1_000_000_000_000_000_000));
        })
        .assert_ok();
}

#[test]
fn test_participate_triggers_rebalance() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    // 1. Create slot (User 1). Cost 1.0. Paid 0.01.
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    // 2. Join (User 2). Paid 0.01.
    setup.blockchain_wrapper
        .execute_tx(&setup.second_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.participate_to_football_slot(1);
        })
        .assert_ok();

    // Fair share is now 0.5 EGLD.
    // User 1 pays remaining to reach 0.5.
    // Amount = 0.5 - 0.01 = 0.49 EGLD.
    let payment_to_half = rust_biguint!(490_000_000_000_000_000);
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &payment_to_half, |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_ok();

    // Verify User 1 contribution is 0.5
    setup.blockchain_wrapper
        .execute_query(&setup.contract_wrapper, |sc| {
            let user1_managed = managed_address!(&setup.first_user_address);
            let contribution = sc.participant_contribution(1, &user1_managed).get();
            assert_eq!(contribution, managed_biguint!(500_000_000_000_000_000));
        })
        .assert_ok();

    // 3. Join (User 3). Paid 0.01.
    // This should trigger rebalance.
    // New fair share = 1.0 / 3 = 0.333333333333333333 EGLD.
    // User 1 was at 0.5. Should be refunded 0.5 - 0.333... = 0.166...

    let balance_before_join = setup.blockchain_wrapper.get_egld_balance(&setup.first_user_address);

    setup.blockchain_wrapper
        .execute_tx(&setup.third_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.participate_to_football_slot(1);
        })
        .assert_ok();

    let balance_after_join = setup.blockchain_wrapper.get_egld_balance(&setup.first_user_address);

    // Check if User 1 got a refund.
    assert!(balance_after_join > balance_before_join);

    // Verify User 1 contribution is now ~0.333
    setup.blockchain_wrapper
        .execute_query(&setup.contract_wrapper, |sc| {
            let user1_managed = managed_address!(&setup.first_user_address);
            let contribution = sc.participant_contribution(1, &user1_managed).get();
            let fair_share = managed_biguint!(1_000_000_000_000_000_000) / managed_biguint!(3);
            assert_eq!(contribution, fair_share);
        })
        .assert_ok();
}

#[test]
fn test_new_participant_old_price() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    // 1. Create slot (User 1) - Cost is 1 EGLD
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    // 2. Change court cost to 2 EGLD
    setup.blockchain_wrapper
        .execute_tx(&setup.owner_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.set_football_court_cost(managed_biguint!(2_000_000_000_000_000_000));
        })
        .assert_ok();

    // 3. User 2 joins
    // Should pay deposit based on OLD price (1 EGLD -> 0.01 EGLD deposit)
    setup.blockchain_wrapper
        .execute_tx(&setup.second_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.participate_to_football_slot(1);
        })
        .assert_ok();
}

#[test]
fn test_pay_remaining_cost() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    // Create slot
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    // Participate
    setup.blockchain_wrapper
        .execute_tx(&setup.second_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.participate_to_football_slot(1);
        })
        .assert_ok();

    // Total cost is 1 EGLD (10^18).
    // 2 participants.
    // Deposit is 0.01 EGLD (10^16).
    // Remaining per person = (10^18 - 2 * 10^16) / 2
    // = (100 * 10^16 - 2 * 10^16) / 2
    // = 98 * 10^16 / 2 = 49 * 10^16 = 0.49 EGLD

    let remaining_payment = rust_biguint!(490_000_000_000_000_000);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &remaining_payment, |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_tx(&setup.second_user_address, &setup.contract_wrapper, &remaining_payment, |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_query(&setup.contract_wrapper, |sc| {
            let slot = sc.reserved_slot(1).get();
            // Total should be 1 EGLD
            assert_eq!(slot.amount, managed_biguint!(1_000_000_000_000_000_000));
        })
        .assert_ok();
}

#[test]
fn test_pay_remaining_wrong_amount() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    // 1 participant. Total 1 EGLD. Deposit 0.01. Remaining 0.99.
    // Try paying 0.5
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(500_000_000_000_000_000), |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_user_error("Sent amount does not match the remaining football court cost");
}

#[test]
fn test_pay_remaining_non_participant() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    // User 2 (not a participant) tries to pay
    setup.blockchain_wrapper
        .execute_tx(&setup.second_user_address, &setup.contract_wrapper, &rust_biguint!(990_000_000_000_000_000), |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_user_error("You are not a participant of this slot");
}

#[test]
fn test_pay_remaining_slot_not_exist() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.pay_remaining_cost(999);
        })
        .assert_user_error("This slot does not exist");
}

#[test]
fn test_pay_remaining_slot_confirmed() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    // Create, Pay, Confirm
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(990_000_000_000_000_000), |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_tx(&setup.owner_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.confirm_slot(1);
        })
        .assert_ok();

    // Try to pay again
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(100), |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_user_error("Slot is already confirmed");
}

#[test]
fn test_double_payment() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    // 1. Create slot (User 1)
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    // 2. Pay remaining cost
    let remaining_payment = rust_biguint!(990_000_000_000_000_000);
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &remaining_payment, |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_ok();

    // 3. Try to pay again
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(100), |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_user_error("You have already paid the remaining cost");
}

#[test]
fn test_confirm_slot() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    // Create slot
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    // Manually add funds to simulate full payment (for testing confirm logic)
    // Or just pay remaining cost
    let remaining_payment = rust_biguint!(990_000_000_000_000_000); // 1 EGLD - 0.01 EGLD
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &remaining_payment, |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_ok();

    // Confirm
    setup.blockchain_wrapper
        .execute_tx(&setup.owner_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.confirm_slot(1);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_query(&setup.contract_wrapper, |sc| {
            let slot = sc.reserved_slot(1).get();
            assert!(slot.is_confirmed);
        })
        .assert_ok();
}

#[test]
fn test_confirm_slot_not_manager() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    // Pay remaining so we pass the funds check
    let remaining = rust_biguint!(990_000_000_000_000_000);
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &remaining, |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_ok();

    // User tries to confirm slot (only manager/owner can)
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.confirm_slot(1);
        })
        .assert_user_error("Only the football field manager can confirm the slot");
}

#[test]
fn test_confirm_slot_insufficient_funds() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    // Create slot (only 0.01 EGLD paid)
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    // Try to confirm immediately (insufficient funds)
    setup.blockchain_wrapper
        .execute_tx(&setup.owner_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.confirm_slot(1);
        })
        .assert_user_error("Insufficient funds to confirm the slot");
}

#[test]
fn test_confirm_slot_fails_on_dust_shortage() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    // 1. Create slot (User 1)
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    // 2. Join (User 2)
    setup.blockchain_wrapper
        .execute_tx(&setup.second_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.participate_to_football_slot(1);
        })
        .assert_ok();

    // 3. Join (User 3)
    setup.blockchain_wrapper
        .execute_tx(&setup.third_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.participate_to_football_slot(1);
        })
        .assert_ok();

    // Cost 1 EGLD. 3 Participants.
    // Fair share = 10^18 / 3 = 333,333,333,333,333,333.
    // Total collected if everyone pays fair share = 999,999,999,999,999,999.
    // Missing 1 wei.

    // User 1 pays remaining
    let remaining_payment = rust_biguint!(323_333_333_333_333_333);
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &remaining_payment, |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_ok();

    // User 2 pays remaining
    setup.blockchain_wrapper
        .execute_tx(&setup.second_user_address, &setup.contract_wrapper, &remaining_payment, |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_ok();

    // User 3 pays remaining
    setup.blockchain_wrapper
        .execute_tx(&setup.third_user_address, &setup.contract_wrapper, &remaining_payment, |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_ok();

    // Try to confirm
    // Expect failure due to dust
    setup.blockchain_wrapper
        .execute_tx(&setup.owner_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.confirm_slot(1);
        })
        .assert_user_error("Insufficient funds to confirm the slot");
}

#[test]
fn test_cancel_football_slot() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    // Create slot
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    // Participate
    setup.blockchain_wrapper
        .execute_tx(&setup.second_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.participate_to_football_slot(1);
        })
        .assert_ok();

    // Check balances before cancel
    let balance_before_cancel_1 = setup.blockchain_wrapper.get_egld_balance(&setup.first_user_address);
    let balance_before_cancel_2 = setup.blockchain_wrapper.get_egld_balance(&setup.second_user_address);

    // Initial 10 EGLD - 0.01 EGLD deposit
    assert_eq!(balance_before_cancel_1, rust_biguint!(9_990_000_000_000_000_000));
    assert_eq!(balance_before_cancel_2, rust_biguint!(9_990_000_000_000_000_000));

    // Cancel
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.cancel_football_slot(1);
        })
        .assert_ok();

    // Check refunds (balances should be back to initial)
    let balance_after_cancel_1 = setup.blockchain_wrapper.get_egld_balance(&setup.first_user_address);
    let balance_after_cancel_2 = setup.blockchain_wrapper.get_egld_balance(&setup.second_user_address);

    assert_eq!(balance_after_cancel_1, rust_biguint!(10_000_000_000_000_000_000));
    assert_eq!(balance_after_cancel_2, rust_biguint!(10_000_000_000_000_000_000));

    // Check slot is cleared
    setup.blockchain_wrapper
        .execute_query(&setup.contract_wrapper, |sc| {
            assert!(sc.reserved_slot(1).is_empty());
        })
        .assert_ok();
}

#[test]
fn test_cancel_slot_not_payer() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    // Second user tries to cancel first user's slot
    setup.blockchain_wrapper
        .execute_tx(&setup.second_user_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.cancel_football_slot(1);
        })
        .assert_user_error("Only the slot payer can cancel the slot");
}

#[test]
fn test_cancel_confirmed_slot() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(990_000_000_000_000_000), |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_tx(&setup.owner_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.confirm_slot(1);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.cancel_football_slot(1);
        })
        .assert_user_error("Cannot cancel a confirmed slot");
}

#[test]
fn test_cancel_slot_not_exist() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.cancel_football_slot(999);
        })
        .assert_user_error("This slot does not exist");
}

#[test]
fn test_cancel_slot_refund_correctness() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_tx(&setup.second_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.participate_to_football_slot(1);
        })
        .assert_ok();

    let remaining_payment = rust_biguint!(490_000_000_000_000_000);
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &remaining_payment, |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_ok();

    let balance_before = setup.blockchain_wrapper.get_egld_balance(&setup.first_user_address);
    assert_eq!(balance_before, rust_biguint!(9_500_000_000_000_000_000));

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.cancel_football_slot(1);
        })
        .assert_ok();

    let balance_after = setup.blockchain_wrapper.get_egld_balance(&setup.first_user_address);
    assert_eq!(balance_after, rust_biguint!(10_000_000_000_000_000_000), "User 1 was not fully refunded");
}

#[test]
fn test_cancel_with_rebalanced_state() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_tx(&setup.second_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.participate_to_football_slot(1);
        })
        .assert_ok();

    let payment_to_half = rust_biguint!(490_000_000_000_000_000);
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &payment_to_half, |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_tx(&setup.third_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.participate_to_football_slot(1);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.cancel_football_slot(1);
        })
        .assert_ok();

    let balance_after_cancel_1 = setup.blockchain_wrapper.get_egld_balance(&setup.first_user_address);

    assert_eq!(balance_after_cancel_1, rust_biguint!(10_000_000_000_000_000_000));
}
#[test]
fn test_pay_court() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    let remaining_payment = rust_biguint!(990_000_000_000_000_000);
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &remaining_payment, |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_tx(&setup.owner_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.confirm_slot(1);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.pay_court(1);
        })
        .assert_ok();

    let owner_balance = setup.blockchain_wrapper.get_egld_balance(&setup.owner_address);
    assert_eq!(owner_balance, rust_biguint!(11_000_000_000_000_000_000));

    setup.blockchain_wrapper
        .execute_query(&setup.contract_wrapper, |sc| {
            assert!(sc.reserved_slot(1).is_empty());
        })
        .assert_ok();
}

#[test]
fn test_pay_court_not_confirmed() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    let remaining = rust_biguint!(990_000_000_000_000_000);
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &remaining, |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.pay_court(1);
        })
        .assert_user_error("Slot is not confirmed");
}

#[test]
fn test_pay_court_not_payer() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    let remaining = rust_biguint!(990_000_000_000_000_000);
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &remaining, |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_tx(&setup.owner_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.confirm_slot(1);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_tx(&setup.second_user_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.pay_court(1);
        })
        .assert_user_error("Only the slot payer can pay for the court");
}

#[test]
fn test_set_football_field_manager() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.owner_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.set_football_field_manager(managed_address!(&setup.first_user_address));
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_query(&setup.contract_wrapper, |sc| {
            assert_eq!(sc.football_field_manager_address().get(), managed_address!(&setup.first_user_address));
        })
        .assert_ok();
}

#[test]
fn test_set_manager_not_manager() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.set_football_field_manager(managed_address!(&setup.first_user_address));
        })
        .assert_user_error("Only the current football field manager can set a new manager");
}

#[test]
fn test_set_manager_zero_address() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.owner_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.set_football_field_manager(managed_address!(&Address::zero()));
        })
        .assert_user_error("Manager address cannot be zero");
}

#[test]
fn test_set_football_court_cost() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.owner_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.set_football_court_cost(managed_biguint!(2_000_000_000_000_000_000));
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_query(&setup.contract_wrapper, |sc| {
            let cost = sc.football_court_cost().get();
            assert_eq!(cost, managed_biguint!(2_000_000_000_000_000_000));

            let deposit = sc.participation_deposit();
            assert_eq!(deposit, managed_biguint!(20_000_000_000_000_000));
        })
        .assert_ok();
}

#[test]
fn test_set_court_cost_not_manager() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.set_football_court_cost(managed_biguint!(2_000_000_000_000_000_000));
        })
        .assert_user_error("Only the football field manager can set the court cost");
}

#[test]
fn test_set_court_cost_zero() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.owner_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.set_football_court_cost(managed_biguint!(0));
        })
        .assert_user_error("Football court cost must be greater than zero");
}

#[test]
fn test_set_court_cost_same_value() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.owner_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.set_football_court_cost(managed_biguint!(1_000_000_000_000_000_000));
        })
        .assert_user_error("New football court cost must be different from the current one");
}

#[test]
fn test_price_change_consistency() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(10_000_000_000_000_000), |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_tx(&setup.owner_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.set_football_court_cost(managed_biguint!(2_000_000_000_000_000_000));
        })
        .assert_ok();

    let remaining_payment = rust_biguint!(990_000_000_000_000_000);
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &remaining_payment, |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_tx(&setup.owner_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.confirm_slot(1);
        })
        .assert_ok();
}

#[test]
fn test_get_slot_status_not_exist() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    setup.blockchain_wrapper
        .execute_query(&setup.contract_wrapper, |sc| {
            sc.get_slot_status(999);
        })
        .assert_user_error("This slot does not exist");
}

#[test]
fn test_full_workflow() {
    let mut setup = ContractSetup::new(football_field_manager::contract_obj);

    // 1. Set new manager (Owner -> User 4)
    setup.blockchain_wrapper
        .execute_tx(&setup.owner_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.set_football_field_manager(managed_address!(&setup.fourth_user_address));
        })
        .assert_ok();

    // 2. Set new cost (User 4 sets to 2 EGLD)
    setup.blockchain_wrapper
        .execute_tx(&setup.fourth_user_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.set_football_court_cost(managed_biguint!(2_000_000_000_000_000_000));
        })
        .assert_ok();

    // 3. Create Slot 1 (User 1) - Deposit 0.02 EGLD
    let deposit = rust_biguint!(20_000_000_000_000_000);
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &deposit, |sc| {
            sc.create_football_slot(100, 200);
        })
        .assert_ok();

    // 4. Participate (User 2) - Deposit 0.02 EGLD
    setup.blockchain_wrapper
        .execute_tx(&setup.second_user_address, &setup.contract_wrapper, &deposit, |sc| {
            sc.participate_to_football_slot(1);
        })
        .assert_ok();

    // 5. Pay Remaining Cost
    // Total 2 EGLD. 2 Participants.
    // Paid so far: 0.04 EGLD.
    // Remaining Total: 1.96 EGLD.
    // Per person: 0.98 EGLD = 980_000_000_000_000_000
    let remaining = rust_biguint!(980_000_000_000_000_000);

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &remaining, |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_tx(&setup.second_user_address, &setup.contract_wrapper, &remaining, |sc| {
            sc.pay_remaining_cost(1);
        })
        .assert_ok();

    // 6. Confirm Slot (User 4 - Manager)
    setup.blockchain_wrapper
        .execute_tx(&setup.fourth_user_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.confirm_slot(1);
        })
        .assert_ok();

    // Check status
    setup.blockchain_wrapper
        .execute_query(&setup.contract_wrapper, |sc| {
            let (slot, participants) = sc.get_slot_status(1);
            assert!(slot.is_confirmed);
            assert_eq!(slot.amount, managed_biguint!(2_000_000_000_000_000_000));
            assert_eq!(participants.len(), 2);
        })
        .assert_ok();

    // 7. Pay Court (User 1 - Payer)
    let manager_balance_before = setup.blockchain_wrapper.get_egld_balance(&setup.fourth_user_address);
    
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.pay_court(1);
        })
        .assert_ok();

    let manager_balance_after = setup.blockchain_wrapper.get_egld_balance(&setup.fourth_user_address);
    // Manager should receive 2 EGLD
    assert_eq!(manager_balance_after - manager_balance_before, rust_biguint!(2_000_000_000_000_000_000));

    // 8. Create and Cancel Slot 2
    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &deposit, |sc| {
            sc.create_football_slot(300, 400);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_tx(&setup.first_user_address, &setup.contract_wrapper, &rust_biguint!(0), |sc| {
            sc.cancel_football_slot(2);
        })
        .assert_ok();

    setup.blockchain_wrapper
        .execute_query(&setup.contract_wrapper, |sc| {
            assert!(sc.reserved_slot(2).is_empty());
        })
        .assert_ok();
}
