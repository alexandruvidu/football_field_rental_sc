#![no_std]

#[allow(unused_imports)]
use multiversx_sc::imports::*;
use multiversx_sc::{derive_imports::*};
use multiversx_sc::types::BigUint;

#[type_abi]
#[derive(TopEncode, TopDecode, NestedEncode)]
pub struct FootballSlot<M: ManagedTypeApi> {
    pub start: u64,
    pub end: u64,
    pub payer: ManagedAddress<M>,
    pub amount: BigUint<M>,
    pub cost: BigUint<M>,
    pub is_confirmed: bool,
}

#[multiversx_sc::contract]
pub trait FootballManager {
    #[view]
    #[storage_mapper("football_field_manager_address")]
    fn football_field_manager_address(&self) -> SingleValueMapper<ManagedAddress>;

    #[view]
    #[storage_mapper("football_court_cost")]
    fn football_court_cost(&self) -> SingleValueMapper<BigUint>;

    #[view]
    #[storage_mapper("participants")]
    fn participants(&self, slot_id: u64) -> UnorderedSetMapper<ManagedAddress>;

    #[view]
    #[storage_mapper("participant_contribution")]
    fn participant_contribution(&self, slot_id: u64, participant: &ManagedAddress) -> SingleValueMapper<BigUint>;

    #[view]
    #[storage_mapper("reserved_slot")]
    fn reserved_slot(&self, slot_id: u64) -> SingleValueMapper<FootballSlot<Self::Api>>;

    #[view]
    #[storage_mapper("next_slot_id")]
    fn next_slot_id(&self) -> SingleValueMapper<u64>;

    #[view]
    fn participation_deposit(&self) -> BigUint {
        self.football_court_cost().get() / 100u64
    }

    #[init]
    fn init(&self) {
        // 1 EGLD
        self.football_court_cost().set(&BigUint::from(1_000_000_000_000_000_000u128));
        self.football_field_manager_address().set(self.blockchain().get_caller());
        self.next_slot_id().set(1);
    }

    #[upgrade]
    fn upgrade(&self) {}

    fn check_overlapping_slots(&self, start: u64, end: u64) -> bool {
        let next_slot_id = self.next_slot_id().get();
        for slot_id in 1..next_slot_id {
            if self.reserved_slot(slot_id).is_empty() {
                continue;
            }
            let slot = self.reserved_slot(slot_id).get();
            require!(!(start < slot.end && end > slot.start), "The new slot overlaps with an existing slot");
        }
        false
    }

    fn rebalance_contributions(&self, slot_id: u64) {
        let mut slot = self.reserved_slot(slot_id).get();
        
        let mut participants_vec = ManagedVec::<Self::Api, ManagedAddress<Self::Api>>::new();
        for addr in self.participants(slot_id).iter() {
            participants_vec.push(addr);
        }
        let participants_count = participants_vec.len() as u64;
        let fair_share = &slot.cost / &BigUint::from(participants_count);

        for participant in participants_vec.iter() {
            let contribution = self.participant_contribution(slot_id, &participant).get();
            if contribution > fair_share {
                let refund = &contribution - &fair_share;
                self.send().direct_egld(&participant, &refund);
                self.participant_contribution(slot_id, &participant).set(&fair_share);
                slot.amount -= &refund;
                
            }
        }
        self.reserved_slot(slot_id).set(&slot);
    }

    #[endpoint]
    #[payable("EGLD")]
    fn create_football_slot(&self, start: u64, end: u64) {
        require!(start < end, "Start time must be before end time");

        self.check_overlapping_slots(start, end);

        let amount_sent = self.call_value().egld();
        let current_cost = self.football_court_cost().get();
        let deposit = &current_cost / 100u64;
        
        require!(
            *amount_sent == deposit,
            "Sent amount does not match the participation deposit"
        );

        let caller = self.blockchain().get_caller();

        let new_slot = FootballSlot {
            start:start,
            end: end,
            payer: caller.clone(),
            amount: amount_sent.clone_value(),
            cost: current_cost.clone(),
            is_confirmed: false,
        };

        let slot_id = self.next_slot_id().get();
        self.participants(slot_id).insert(caller.clone());
        self.participant_contribution(slot_id, &caller).set(&*amount_sent);
        self.reserved_slot(slot_id).set(&new_slot);
        self.next_slot_id().set(slot_id + 1);

        self.slot_created_event(slot_id, start, end, &caller, &current_cost);
    }

    #[endpoint]
    #[payable("EGLD")]
    fn participate_to_football_slot(&self, slot_id: u64) {
        require!(!self.reserved_slot(slot_id).is_empty(), "This slot does not exist");

        let caller = self.blockchain().get_caller();
        require!(!self.participants(slot_id).contains(&caller), "You have already joined this slot");
        require!(self.participants(slot_id).len() < 100, "Slot is full");

        let mut slot = self.reserved_slot(slot_id).get();
        let deposit = &slot.cost / 100u64;

        let payment = self.call_value().egld();
        require!(*payment == deposit, "Incorrect participation deposit amount");

        self.participants(slot_id).insert(caller.clone());
        self.participant_contribution(slot_id, &caller).set(&*payment);

        slot.amount += payment.clone_value();
        self.reserved_slot(slot_id).set(&slot);

        self.participant_joined_event(slot_id, &caller, &payment);

        self.rebalance_contributions(slot_id);
    }

    #[endpoint]
    fn cancel_football_slot(&self, slot_id: u64) {
        require!(!self.reserved_slot(slot_id).is_empty(), "This slot does not exist");
        let slot = self.reserved_slot(slot_id).get();
        require!(!slot.is_confirmed, "Cannot cancel a confirmed slot");
        let caller = self.blockchain().get_caller();
        require!(slot.payer == caller, "Only the slot payer can cancel the slot");
        
        let mut participants_vec = ManagedVec::<Self::Api, ManagedAddress<Self::Api>>::new();
        for addr in self.participants(slot_id).iter() {
            participants_vec.push(addr);
        }

        for addr in participants_vec.iter() {
            self.participants(slot_id).swap_remove(&addr);
            let contribution = self.participant_contribution(slot_id, &addr).get();
            self.send().direct_egld(&addr, &contribution);
            self.participant_contribution(slot_id, &addr).clear();
        }
        self.reserved_slot(slot_id).clear();
        self.slot_cancelled_event(slot_id);
    }

    #[endpoint]
    fn set_football_field_manager(&self, football_field_manager_address: ManagedAddress) {
        let caller = self.blockchain().get_caller();
        let current_manager = self.football_field_manager_address().get();
        require!(caller == current_manager, "Only the current football field manager can set a new manager");
        require!(football_field_manager_address != ManagedAddress::zero(), "Manager address cannot be zero");
        
        self.football_field_manager_address().set(&football_field_manager_address);
        self.football_field_manager_set_event(&current_manager, &football_field_manager_address);
    }

    #[endpoint]
    #[payable("EGLD")]
    fn pay_remaining_cost(&self, slot_id: u64) {
        require!(!self.reserved_slot(slot_id).is_empty(), "This slot does not exist");
        let slot = self.reserved_slot(slot_id).get();
        require!(!slot.is_confirmed, "Slot is already confirmed");
        let caller = self.blockchain().get_caller();
        require!(self.participants(slot_id).contains(&caller), "You are not a participant of this slot");
        
        let total_cost = &slot.cost;
        let deposit = total_cost / 100u64;

        let current_contribution = self.participant_contribution(slot_id, &caller).get();
        require!(current_contribution == deposit, "You have already paid the remaining cost");

        let participants_count = self.participants(slot_id).len() as u64;
        let required_amount = (total_cost - &(BigUint::from(participants_count) * deposit)) / BigUint::from(participants_count);
        
        let payment = self.call_value().egld();
        require!(*payment == required_amount, "Sent amount does not match the remaining football court cost");

        self.participant_contribution(slot_id, &caller).update(|contribution| *contribution += &*payment);

        let mut updated_slot = slot;
        updated_slot.amount += payment.clone_value();
        self.reserved_slot(slot_id).set(&updated_slot);

        self.remaining_cost_paid_event(slot_id, &caller, &payment);
    }

    #[endpoint]
    fn pay_court(&self, slot_id: u64) {
        require!(!self.reserved_slot(slot_id).is_empty(), "This slot does not exist");
        let slot = self.reserved_slot(slot_id).get();
        require!(slot.is_confirmed, "Slot is not confirmed");
        let caller = self.blockchain().get_caller();
        require!(slot.payer == caller, "Only the slot payer can pay for the court");

        require!(slot.amount == slot.cost, "Amount gathered does not match the football court cost");

        let manager_address = self.football_field_manager_address().get();
        self.send().direct_egld(&manager_address, &slot.amount);
        
        // Cleanup
        let mut participants_vec = ManagedVec::<Self::Api, ManagedAddress<Self::Api>>::new();
        for addr in self.participants(slot_id).iter() {
            participants_vec.push(addr);
        }

        for addr in participants_vec.iter() {
            self.participant_contribution(slot_id, &addr).clear();
            self.participants(slot_id).swap_remove(&addr);
        }
        
        self.reserved_slot(slot_id).clear();
        self.court_paid_event(slot_id, &slot.amount);
    }

    #[endpoint]
    fn set_football_court_cost(&self, football_court_cost: BigUint) {
        let caller = self.blockchain().get_caller();
        require!(caller == self.football_field_manager_address().get(), "Only the football field manager can set the court cost");
        require!(football_court_cost > BigUint::zero(), "Football court cost must be greater than zero");
        
        let old_cost = self.football_court_cost().get();
        require!(football_court_cost != old_cost, "New football court cost must be different from the current one");
        
        self.football_court_cost().set(&football_court_cost);
        self.football_court_cost_set_event(&old_cost, &football_court_cost);
    }

    #[endpoint]
    fn confirm_slot(&self, slot_id: u64) {
        require!(!self.reserved_slot(slot_id).is_empty(), "This slot does not exist");
        let mut slot = self.reserved_slot(slot_id).get();
        require!(slot.amount == slot.cost, "Insufficient funds to confirm the slot");
        require!(!slot.is_confirmed, "Slot is already confirmed");
        let caller = self.blockchain().get_caller();
        require!(caller == self.football_field_manager_address().get(), "Only the football field manager can confirm the slot");
        slot.is_confirmed = true;
        self.reserved_slot(slot_id).set(&slot);
        self.slot_confirmed_event(slot_id);
    }

    #[view]
    fn get_slot_status(&self, slot_id: u64) -> (FootballSlot<Self::Api>, ManagedVec<ManagedAddress<Self::Api>>) {
        require!(!self.reserved_slot(slot_id).is_empty(), "This slot does not exist");
        
        let slot = self.reserved_slot(slot_id).get();
        
        let mut participants = ManagedVec::new();
        for participant in self.participants(slot_id).iter() {
            participants.push(participant);
        }

        (slot, participants)
    }

    #[event("slotCreated")]
    fn slot_created_event(
        &self,
        #[indexed] slot_id: u64,
        #[indexed] start: u64,
        #[indexed] end: u64,
        #[indexed] payer: &ManagedAddress,
        cost: &BigUint,
    );

    #[event("participantJoined")]
    fn participant_joined_event(
        &self,
        #[indexed] slot_id: u64,
        #[indexed] participant: &ManagedAddress,
        amount: &BigUint,
    );

    #[event("remainingCostPaid")]
    fn remaining_cost_paid_event(
        &self,
        #[indexed] slot_id: u64,
        #[indexed] participant: &ManagedAddress,
        amount: &BigUint,
    );

    #[event("slotConfirmed")]
    fn slot_confirmed_event(&self, #[indexed] slot_id: u64);

    #[event("slotCancelled")]
    fn slot_cancelled_event(&self, #[indexed] slot_id: u64);

    #[event("courtPaid")]
    fn court_paid_event(&self, #[indexed] slot_id: u64, amount: &BigUint);

    #[event("footballFieldManagerSet")]
    fn football_field_manager_set_event(
        &self,
        #[indexed] old_manager: &ManagedAddress,
        #[indexed] new_manager: &ManagedAddress,
    );

    #[event("footballCourtCostSet")]
    fn football_court_cost_set_event(
        &self,
        #[indexed] old_cost: &BigUint,
        #[indexed] new_cost: &BigUint,
    );
}
