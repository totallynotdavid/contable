use super::lado_asiento::LadoAsiento;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct TotalesDebeHaber {
    pub(crate) debit: i128,
    pub(crate) credit: i128,
}

impl TotalesDebeHaber {
    pub(crate) fn add(&mut self, side: LadoAsiento, amount: i128) -> Option<()> {
        let total = match side {
            LadoAsiento::Debe => &mut self.debit,
            LadoAsiento::Haber => &mut self.credit,
        };
        *total = total.checked_add(amount)?;
        Some(())
    }

    pub(crate) fn add_amounts(&mut self, debit: i128, credit: i128) -> Option<()> {
        let debit_total = self.debit.checked_add(debit)?;
        let credit_total = self.credit.checked_add(credit)?;
        self.debit = debit_total;
        self.credit = credit_total;
        Some(())
    }

    pub(crate) fn net(self) -> Option<i128> {
        self.debit.checked_sub(self.credit)
    }

    pub(crate) fn side_balances(self) -> Option<Self> {
        let net = self.net()?;
        if net >= 0 {
            Some(Self {
                debit: net,
                credit: 0,
            })
        } else {
            Some(Self {
                debit: 0,
                credit: net.checked_neg()?,
            })
        }
    }
}
