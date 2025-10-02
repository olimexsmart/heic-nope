export const IconButton = ({ variant, text, icon, onClick, isDisabled = false, className = "" }:
  { variant: string, text: string, icon: string, onClick: () => void, isDisabled?:boolean, className?: string }) => {

  return (
    <button
      className={`btn btn-${variant} ${className}`}
      onClick={onClick}
      disabled={isDisabled}
    >
      {text}
      <i className={`bi bi-${icon} ms-2`}></i>
    </button>
  )
}