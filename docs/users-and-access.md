# Users and access

The `ut1030` command exposes the CSV profile workflow under the SQL menu name.
SQL-specific field and persistence behavior remains unverified.

The `ut0060` command exposes the CSV company-assignment workflow under the SQL
menu name. Company codes contain one to four letters or digits to preserve the
four-character IDs in the supplied CTCIAS data.

The `ut1060` command exposes the CSV program-access workflow under the SQL
menu name. Program codes contain one to eight letters or digits.

Initialize the user and access catalogs. Create the first administrator in the
same way as any other user; the account file must have been initialized first.

```sh
contable usuarios inicializar users.csv
contable usuarios programas inicializar program-access.csv
contable usuarios companias inicializar company-access.csv
```

Add a user. The command prompts for the password twice without echoing it.

```sh
contable usuarios agregar users.csv users-new.csv ADM "Contabilidad" master
```

The password is limited to eight letters or digits to match the manual's input
rule. Contable stores an Argon2id hash. It does not store the password.

List and search active users without exposing password hashes:

```sh
contable usuarios listar users-new.csv
contable usuarios listar users-new.csv contabilidad
contable usuarios consultar users-new.csv ADM
```

Modify a profile or password, or mark an account deleted:

```sh
contable usuarios modificar users-new.csv users-updated.csv ADM \
  "Contabilidad central" supervisor
contable usuarios cambiar-clave users-updated.csv users-password.csv ADM
contable usuarios eliminar users-password.csv users-deleted.csv ADM
```

The user catalog columns are `user_code,name,role,password_hash,_deleted`.
User codes contain one to five letters or digits. Names contain one to 40
characters. Roles are `Master`, `Supervisor`, and `Operador`. Deleted codes stay
reserved so old access rows cannot attach to a different person.

Assign menu program access to operators. The program code is the legacy menu
module code, such as `CTMOVI12`.

```sh
contable ut1060 asignar users.csv program-access.csv \
  program-access-new.csv OP01 CTMOVI12 S
contable ut1060 listar users.csv program-access-new.csv OP01
```

`S` grants access; `N` records a disabled option. `Master` and `Supervisor`
accounts already have access to all program codes and cannot receive operator
grants. The catalog columns are
`user_code,program_code,allowed,_deleted`. Use `ut1060 eliminar` to remove an
operator's program grant. The descriptive `usuarios programas` command uses
the same CSV workflow.

Assign company access to any role. The company code must be active in the
native `companies.csv` catalog.

```sh
contable usuarios companias asignar users.csv companies.csv \
  company-access.csv company-access-new.csv OP01 AB
contable usuarios companias listar users.csv company-access-new.csv OP01
contable usuarios companias consultar users.csv company-access-new.csv OP01 AB
contable usuarios companias modificar users.csv companies.csv \
  company-access-new.csv company-access-updated.csv OP01 AB OP01 AC
```

The company access columns are `user_code,company_code,_deleted`. A user must
have a company assignment even when the role grants access to every program.

Authenticate a user or check one program/company pair:

```sh
contable usuarios autenticar users.csv OP01
contable usuarios autorizar users.csv program-access-new.csv \
  company-access-new.csv OP01 CTMOVI12 AB
```

Both commands prompt for the password without echoing it. `autorizar` checks
the role's program access and the company assignment. The accounting command
dispatcher does not yet apply these checks to other commands.

Commands write a new output file and keep each input file unchanged. Initialize
each catalog once, then pass its current version and a new output path to every
change command.
