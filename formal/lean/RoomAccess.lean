import Std

namespace RoomAccess

inductive Role
  | Viewer | Editor | Admin | Owner
  deriving DecidableEq, Repr

def canEdit : Role → Bool
  | .Viewer => false
  | .Editor => true
  | .Admin => true
  | .Owner => true

def canManage : Role → Bool
  | .Viewer => false
  | .Editor => false
  | .Admin => true
  | .Owner => true

def isOwner : Role → Bool
  | .Viewer => false
  | .Editor => false
  | .Admin => false
  | .Owner => true

def canInvite (role : Role) : Role → Bool
  | .Viewer => canManage role
  | .Editor => canManage role
  | .Admin => isOwner role
  | .Owner => false

theorem only_writers_edit (role : Role) :
    canEdit role = true ↔ role ≠ .Viewer := by
  cases role <;> decide

theorem only_managers_share (role guest : Role) :
    canInvite role guest = true ↔
      ((role = .Owner ∨ role = .Admin) ∧ (guest = .Viewer ∨ guest = .Editor)) ∨
      (role = .Owner ∧ guest = .Admin) := by
  cases role <;> cases guest <;> decide

theorem owner_cannot_be_invited (role : Role) : canInvite role .Owner = false := rfl

end RoomAccess
